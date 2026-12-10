//! `/maps` pelo `Router` real contra o Postgres: criar e abrir, as três ordens,
//! a busca, renomear com `doc_version`, mover, duplicar, a lixeira e o isolamento por dono.

mod support;

use std::sync::Arc;

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use support::{
    FakeClock, Reply, SupportError, TwoOwners, create_folder, create_map, json_request, send,
    two_owners,
};
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

type TestResult = Result<(), SupportError>;

const START: OffsetDateTime = datetime!(2026-12-02 10:00 UTC);

const REFERENCE_DOCUMENT: &str = r##"{"schema_version":7,"name":"Cripta do Rei Afogado","grid":{"color":"#000000","opacity":0.25,"thickness":0.02,"style":"line","visible":true},"background":"#d9cfb8","lighting":{"enabled":false,"ambient":{"color":"#1b2440","darkness":0.7}},"layers":[{"id":"00000000-0000-7000-8000-000000000001","name":"Chão","visible":true,"locked":false,"opacity":1.0,"content":{"kind":"floor","shapes":[]}},{"id":"00000000-0000-7000-8000-000000000002","name":"Paredes","visible":true,"locked":false,"opacity":1.0,"content":{"kind":"walls","walls":[]}},{"id":"00000000-0000-7000-8000-000000000003","name":"Objetos","visible":true,"locked":false,"opacity":1.0,"content":{"kind":"objects","objects":[]}},{"id":"00000000-0000-7000-8000-000000000004","name":"Iluminação","visible":true,"locked":false,"opacity":1.0,"content":{"kind":"lighting","lights":[],"areas":[]}}]}"##;

struct Library {
    owners: TwoOwners,
    clock: Arc<FakeClock>,
}

async fn library(pool: &PgPool) -> Result<Library, SupportError> {
    let clock = Arc::new(FakeClock::new(START));
    let owners = two_owners(pool, clock.clone()).await?;
    Ok(Library { owners, clock })
}

impl Library {
    async fn call(
        &self,
        (method, uri): (Method, &str),
        token: &str,
        body: Option<Value>,
    ) -> Result<Reply, SupportError> {
        let request = json_request(method, uri, Some(token), body.as_ref())?;
        send(&self.owners.router, request).await
    }

    async fn map_of_a(&self, name: &str, folder: Option<&str>) -> Result<String, SupportError> {
        self.clock.advance(Duration::minutes(1));
        create_map(&self.owners.router, &self.owners.token_a, name, folder).await
    }

    async fn names(&self, query: &str, token: &str) -> Result<Vec<String>, SupportError> {
        let reply = self
            .call((Method::GET, &format!("/maps?{query}")), token, None)
            .await?;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
        let maps = reply.body["maps"].as_array().ok_or("list without maps")?;
        Ok(maps
            .iter()
            .filter_map(|map| map["name"].as_str().map(str::to_owned))
            .collect())
    }
}

async fn tag_map(pool: &PgPool, owner: &str, map: &str, tag: &str) -> Result<Uuid, SupportError> {
    let tag_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO tags (id, owner_id, name) SELECT $1, id, $3 FROM users WHERE username = $2",
    )
    .bind(tag_id)
    .bind(owner)
    .bind(tag)
    .execute(pool)
    .await?;
    sqlx::query("INSERT INTO map_tags (map_id, tag_id) VALUES ($1, $2)")
        .bind(Uuid::parse_str(map)?)
        .bind(tag_id)
        .execute(pool)
        .await?;
    Ok(tag_id)
}

async fn stored_row(pool: &PgPool, map: &str) -> Result<(String, i64, Option<Uuid>), SupportError> {
    let row = sqlx::query_as("SELECT name, doc_version, folder_id FROM maps WHERE id = $1")
        .bind(Uuid::parse_str(map)?)
        .fetch_one(pool)
        .await?;
    Ok(row)
}

#[sqlx::test]
async fn create_answers_version_1_and_open_returns_the_reference_document(
    pool: PgPool,
) -> TestResult {
    let library = library(&pool).await?;
    let token = library.owners.token_a.clone();

    let created = library
        .call(
            (Method::POST, "/maps"),
            &token,
            Some(json!({"name": "Cripta do Rei Afogado", "folder_id": null})),
        )
        .await?;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    assert_eq!(created.body["doc_version"], 1);
    assert_eq!(created.body["folder_id"], Value::Null);

    let id = created.body["id"].as_str().ok_or("no id")?;
    let opened = library
        .call((Method::GET, &format!("/maps/{id}")), &token, None)
        .await?;
    assert_eq!(opened.status, StatusCode::OK, "{}", opened.body);
    let reference: Value = serde_json::from_str(REFERENCE_DOCUMENT)?;
    assert_eq!(opened.body["document"], reference);
    assert_eq!(opened.body["summary"]["id"], id);
    Ok(())
}

#[sqlx::test]
async fn name_order_ignores_case_and_edited_order_puts_the_renamed_first(
    pool: PgPool,
) -> TestResult {
    let library = library(&pool).await?;
    let token = library.owners.token_a.clone();
    let crypt = library.map_of_a("Cripta", None).await?;
    library.map_of_a("abismo", None).await?;
    library.map_of_a("Baluarte", None).await?;

    assert_eq!(
        library.names("folder=root&sort=name", &token).await?,
        ["abismo", "Baluarte", "Cripta"]
    );
    assert_eq!(
        library.names("folder=root&sort=created", &token).await?,
        ["Baluarte", "abismo", "Cripta"]
    );

    library.clock.advance(Duration::minutes(1));
    let body = json!({"doc_version": 1, "name": "Cripta Velha"});
    let renamed = library
        .call(
            (Method::PATCH, &format!("/maps/{crypt}")),
            &token,
            Some(body),
        )
        .await?;
    assert_eq!(renamed.status, StatusCode::OK, "{}", renamed.body);
    assert_eq!(
        library.names("folder=root&sort=edited", &token).await?,
        ["Cripta Velha", "Baluarte", "abismo"]
    );
    Ok(())
}

#[sqlx::test]
async fn folder_scope_lists_only_that_folder(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let token = library.owners.token_a.clone();
    let folder = create_folder(&library.owners.router, &token, "Ravenloft", None).await?;
    library.map_of_a("Castelo", Some(&folder)).await?;
    library.map_of_a("Vila", None).await?;

    assert_eq!(
        library.names(&format!("folder={folder}"), &token).await?,
        ["Castelo"]
    );
    assert_eq!(library.names("folder=root", &token).await?, ["Vila"]);
    Ok(())
}

#[sqlx::test]
async fn search_finds_by_map_or_tag_name_anywhere_and_escapes_wildcards(
    pool: PgPool,
) -> TestResult {
    let library = library(&pool).await?;
    let token = library.owners.token_a.clone();
    let folder = create_folder(&library.owners.router, &token, "Campanha", None).await?;
    library.map_of_a("Cripta do Rei", Some(&folder)).await?;
    let tomb = library.map_of_a("Tumba sem nome", None).await?;
    tag_map(&pool, "mestre", &tomb, "cripta").await?;
    library.map_of_a("Floresta", None).await?;
    library.map_of_a("Sala 1000", None).await?;
    library.map_of_a("100% de chance", None).await?;

    let found = library.names("q=cripta&sort=name", &token).await?;
    assert_eq!(found, ["Cripta do Rei", "Tumba sem nome"]);
    assert_eq!(library.names("q=100%25", &token).await?, ["100% de chance"]);
    Ok(())
}

#[sqlx::test]
async fn tag_scope_lists_tagged_maps_from_any_folder_and_returns_their_tags(
    pool: PgPool,
) -> TestResult {
    let library = library(&pool).await?;
    let token = library.owners.token_a.clone();
    let folder = create_folder(&library.owners.router, &token, "Campanha", None).await?;
    let castle = library.map_of_a("Castelo", Some(&folder)).await?;
    library.map_of_a("Vila", None).await?;
    let tag = tag_map(&pool, "mestre", &castle, "Chefe").await?;

    let reply = library
        .call((Method::GET, &format!("/maps?tag={tag}")), &token, None)
        .await?;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    let maps = reply.body["maps"].as_array().ok_or("no maps")?;
    assert_eq!(maps.len(), 1);
    assert_eq!(
        maps[0]["tags"],
        json!([{"id": tag.to_string(), "name": "Chefe"}])
    );
    let foreign = library
        .call(
            (Method::GET, &format!("/maps?tag={tag}")),
            &library.owners.token_b,
            None,
        )
        .await?;
    assert_eq!(foreign.status, StatusCode::NOT_FOUND, "{}", foreign.body);
    Ok(())
}

#[sqlx::test]
async fn invalid_query_is_400(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let token = library.owners.token_a.clone();

    for query in ["", "folder=root&q=x", "folder=root&sort=size"] {
        let reply = library
            .call((Method::GET, &format!("/maps?{query}")), &token, None)
            .await?;
        assert_eq!(
            reply.status,
            StatusCode::BAD_REQUEST,
            "{query}: {}",
            reply.body
        );
        assert_eq!(reply.body, json!({"code": "INVALID_BODY"}));
    }
    Ok(())
}

#[sqlx::test]
async fn rename_bumps_the_version_and_the_same_rename_again_is_409(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let token = library.owners.token_a.clone();
    let map = library.map_of_a("Taverna", None).await?;
    let uri = format!("/maps/{map}");

    let first = library
        .call(
            (Method::PATCH, &uri),
            &token,
            Some(json!({"doc_version": 1, "name": "Estalagem"})),
        )
        .await?;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    assert_eq!(first.body["doc_version"], 2);

    let stale = library
        .call(
            (Method::PATCH, &uri),
            &token,
            Some(json!({"doc_version": 1, "name": "Pousada"})),
        )
        .await?;
    assert_eq!(stale.status, StatusCode::CONFLICT, "{}", stale.body);
    assert_eq!(stale.body, json!({"code": "DOC_VERSION_CONFLICT"}));
    assert_eq!(
        stored_row(&pool, &map).await?,
        ("Estalagem".to_owned(), 2, None)
    );
    let opened = library.call((Method::GET, &uri), &token, None).await?;
    assert_eq!(opened.body["document"]["name"], "Estalagem");
    Ok(())
}

#[sqlx::test]
async fn move_to_root_clears_the_folder_and_keeps_the_version(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let token = library.owners.token_a.clone();
    let folder = create_folder(&library.owners.router, &token, "Campanha", None).await?;
    let map = library.map_of_a("Castelo", Some(&folder)).await?;

    let moved = library
        .call(
            (Method::PUT, &format!("/maps/{map}/folder")),
            &token,
            Some(json!({"folder_id": null})),
        )
        .await?;

    assert_eq!(moved.status, StatusCode::OK, "{}", moved.body);
    assert_eq!(moved.body["folder_id"], Value::Null);
    assert_eq!(moved.body["doc_version"], 1);
    assert_eq!(
        stored_row(&pool, &map).await?,
        ("Castelo".to_owned(), 1, None)
    );
    Ok(())
}

#[sqlx::test]
async fn duplicate_copies_document_and_tags_with_a_copy_name(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let token = library.owners.token_a.clone();
    let map = library.map_of_a("Taverna", None).await?;
    let tag = tag_map(&pool, "mestre", &map, "Cidade").await?;

    let copy = library
        .call(
            (Method::POST, &format!("/maps/{map}/duplicate")),
            &token,
            None,
        )
        .await?;

    assert_eq!(copy.status, StatusCode::CREATED, "{}", copy.body);
    assert_eq!(copy.body["name"], "Taverna (cópia)");
    assert_eq!(copy.body["doc_version"], 1);
    let copy_id = copy.body["id"].as_str().ok_or("no id")?;
    assert_ne!(copy_id, map);
    let opened = library
        .call((Method::GET, &format!("/maps/{copy_id}")), &token, None)
        .await?;
    assert_eq!(opened.body["document"]["name"], "Taverna (cópia)");
    assert_eq!(
        opened.body["summary"]["tags"],
        json!([{"id": tag.to_string(), "name": "Cidade"}])
    );
    Ok(())
}

#[sqlx::test]
async fn delete_hides_the_map_from_list_and_open(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let token = library.owners.token_a.clone();
    let map = library.map_of_a("Taverna", None).await?;
    let uri = format!("/maps/{map}");

    let deleted = library.call((Method::DELETE, &uri), &token, None).await?;

    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
    assert_eq!(
        library.names("folder=root", &token).await?,
        Vec::<String>::new()
    );
    assert_eq!(
        library
            .call((Method::GET, &uri), &token, None)
            .await?
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        library
            .call((Method::DELETE, &uri), &token, None)
            .await?
            .status,
        StatusCode::NOT_FOUND
    );
    Ok(())
}

#[sqlx::test]
async fn another_owner_gets_404_everywhere_and_the_map_stays_intact(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let folder = create_folder(
        &library.owners.router,
        &library.owners.token_a,
        "Campanha",
        None,
    )
    .await?;
    let map = library.map_of_a("Taverna", None).await?;
    let token_b = library.owners.token_b.clone();
    let uri = format!("/maps/{map}");

    assert_eq!(
        library.names("folder=root", &token_b).await?,
        Vec::<String>::new()
    );
    let attempts = [
        (Method::GET, uri.clone(), None),
        (
            Method::PATCH,
            uri.clone(),
            Some(json!({"doc_version": 1, "name": "Minha"})),
        ),
        (
            Method::PUT,
            format!("{uri}/folder"),
            Some(json!({"folder_id": null})),
        ),
        (Method::POST, format!("{uri}/duplicate"), None),
        (Method::DELETE, uri.clone(), None),
        (Method::GET, format!("/maps?folder={folder}"), None),
        (
            Method::POST,
            "/maps".to_owned(),
            Some(json!({"name": "Intrusa", "folder_id": folder})),
        ),
    ];
    for (method, path, body) in attempts {
        let reply = library
            .call((method.clone(), &path), &token_b, body)
            .await?;
        assert_eq!(
            reply.status,
            StatusCode::NOT_FOUND,
            "{method} {path}: {}",
            reply.body
        );
    }
    assert_eq!(
        stored_row(&pool, &map).await?,
        ("Taverna".to_owned(), 1, None)
    );
    assert_eq!(
        library
            .names("folder=root", &library.owners.token_a)
            .await?,
        ["Taverna"]
    );
    Ok(())
}

#[sqlx::test]
async fn id_that_is_not_a_uuid_is_404(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;

    let reply = library
        .call((Method::GET, "/maps/abc"), &library.owners.token_a, None)
        .await?;

    assert_eq!(reply.status, StatusCode::NOT_FOUND, "{}", reply.body);
    Ok(())
}

#[sqlx::test]
async fn without_a_token_is_401(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;

    let reply = send(
        &library.owners.router,
        json_request(Method::GET, "/maps?folder=root", None, None)?,
    )
    .await?;

    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    Ok(())
}
