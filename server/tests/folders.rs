//! `/folders` pelo `Router` real contra o Postgres: criar, listar com contagens,
//! renomear e mover, as recusas da árvore, a lixeira da subárvore e o isolamento por dono.

mod support;

use std::sync::Arc;

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use support::{
    FakeClock, Reply, SupportError, TwoOwners, create_folder, json_request, send, two_owners,
};
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

type TestResult = Result<(), SupportError>;

const START: OffsetDateTime = datetime!(2026-12-02 10:00 UTC);

async fn owners(pool: &PgPool) -> Result<TwoOwners, SupportError> {
    two_owners(pool, Arc::new(FakeClock::new(START))).await
}

async fn call(
    owners: &TwoOwners,
    (method, uri): (Method, &str),
    token: &str,
    body: Option<Value>,
) -> Result<Reply, SupportError> {
    let request = json_request(method, uri, Some(token), body.as_ref())?;
    send(&owners.router, request).await
}

async fn listed(owners: &TwoOwners, token: &str) -> Result<Value, SupportError> {
    let reply = call(owners, (Method::GET, "/folders"), token, None).await?;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    Ok(reply.body)
}

async fn insert_map(
    pool: &PgPool,
    owner: &str,
    folder: Option<&str>,
) -> Result<Uuid, SupportError> {
    let id = Uuid::now_v7();
    let folder = folder.map(Uuid::parse_str).transpose()?;
    sqlx::query(
        "INSERT INTO maps (id, owner_id, folder_id, name, document, schema_version) \
         SELECT $1, id, $3, 'Cripta', '{}'::jsonb, 1 FROM users WHERE username = $2",
    )
    .bind(id)
    .bind(owner)
    .bind(folder)
    .execute(pool)
    .await?;
    Ok(id)
}

async fn trash_marks(
    pool: &PgPool,
    table: &str,
    id: &str,
) -> Result<(Option<OffsetDateTime>, Option<Uuid>), SupportError> {
    let query = match table {
        "maps" => "SELECT deleted_at, trash_root_id FROM maps WHERE id = $1",
        _ => "SELECT deleted_at, trash_root_id FROM folders WHERE id = $1",
    };
    let marks = sqlx::query_as(query)
        .bind(Uuid::parse_str(id)?)
        .fetch_one(pool)
        .await?;
    Ok(marks)
}

async fn chain(owners: &TwoOwners, levels: usize) -> Result<Vec<String>, SupportError> {
    let mut ids: Vec<String> = Vec::new();
    for level in 0..levels {
        let name = format!("Nível {level}");
        let parent = ids.last().map(String::as_str);
        ids.push(create_folder(&owners.router, &owners.token_a, &name, parent).await?);
    }
    Ok(ids)
}

#[sqlx::test(migrations = "./migrations")]
async fn created_folder_is_listed_with_no_maps(pool: PgPool) -> TestResult {
    let owners = owners(&pool).await?;

    let body = json!({"name": "Ravenloft", "parent_id": null});
    let reply = call(
        &owners,
        (Method::POST, "/folders"),
        &owners.token_a,
        Some(body),
    )
    .await?;

    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.body);
    let list = listed(&owners, &owners.token_a).await?;
    assert_eq!(list["folders"].as_array().map(Vec::len), Some(1));
    assert_eq!(list["folders"][0]["name"], "Ravenloft");
    assert_eq!(list["folders"][0]["map_count"], 0);
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn counts_are_of_live_direct_children(pool: PgPool) -> TestResult {
    let owners = owners(&pool).await?;
    let ids = chain(&owners, 2).await?;
    insert_map(&pool, "mestre", Some(&ids[0])).await?;
    insert_map(&pool, "mestre", None).await?;

    let list = listed(&owners, &owners.token_a).await?;

    let top = &list["folders"][0];
    assert_eq!(
        (top["map_count"].as_u64(), top["folder_count"].as_u64()),
        (Some(1), Some(1))
    );
    assert_eq!(list["root_map_count"], 1);
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn sibling_folders_may_share_a_name(pool: PgPool) -> TestResult {
    let owners = owners(&pool).await?;

    create_folder(&owners.router, &owners.token_a, "Ravenloft", None).await?;
    create_folder(&owners.router, &owners.token_a, "Ravenloft", None).await?;

    let list = listed(&owners, &owners.token_a).await?;
    assert_eq!(list["folders"].as_array().map(Vec::len), Some(2));
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn rename_and_move_answer_the_changed_folder(pool: PgPool) -> TestResult {
    let owners = owners(&pool).await?;
    let ids = chain(&owners, 2).await?;

    let uri = format!("/folders/{}", ids[1]);
    let body = json!({"name": "Barovia", "parent_id": null});
    let reply = call(&owners, (Method::PATCH, &uri), &owners.token_a, Some(body)).await?;

    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    assert_eq!(
        (&reply.body["name"], &reply.body["parent_id"]),
        (&json!("Barovia"), &Value::Null)
    );
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn moving_into_own_descendant_is_422(pool: PgPool) -> TestResult {
    let owners = owners(&pool).await?;
    let ids = chain(&owners, 3).await?;

    let uri = format!("/folders/{}", ids[0]);
    let body = json!({"parent_id": ids[2]});
    let reply = call(&owners, (Method::PATCH, &uri), &owners.token_a, Some(body)).await?;

    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(reply.body["code"], "FOLDER_INTO_ITSELF");
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn seventeenth_level_is_422(pool: PgPool) -> TestResult {
    let owners = owners(&pool).await?;
    let ids = chain(&owners, 16).await?;

    let body = json!({"name": "Fundo demais", "parent_id": ids[15]});
    let reply = call(
        &owners,
        (Method::POST, "/folders"),
        &owners.token_a,
        Some(body),
    )
    .await?;

    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(reply.body["code"], "FOLDER_TOO_DEEP");
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn delete_trashes_the_subtree_and_its_maps_with_one_root(pool: PgPool) -> TestResult {
    let owners = owners(&pool).await?;
    let ids = chain(&owners, 3).await?;
    let map = insert_map(&pool, "mestre", Some(&ids[2])).await?;

    let uri = format!("/folders/{}", ids[0]);
    let reply = call(&owners, (Method::DELETE, &uri), &owners.token_a, None).await?;

    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    assert_eq!(
        trash_marks(&pool, "folders", &ids[0]).await?,
        (Some(START), None)
    );
    let root = Some(Uuid::parse_str(&ids[0])?);
    for below in &ids[1..] {
        assert_eq!(
            trash_marks(&pool, "folders", below).await?,
            (Some(START), root)
        );
    }
    assert_eq!(
        trash_marks(&pool, "maps", &map.to_string()).await?,
        (Some(START), root)
    );
    assert_eq!(
        listed(&owners, &owners.token_a).await?["folders"],
        json!([])
    );
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn deleting_a_trashed_folder_is_404(pool: PgPool) -> TestResult {
    let owners = owners(&pool).await?;
    let id = create_folder(&owners.router, &owners.token_a, "Ravenloft", None).await?;
    let uri = format!("/folders/{id}");
    call(&owners, (Method::DELETE, &uri), &owners.token_a, None).await?;

    let again = call(&owners, (Method::DELETE, &uri), &owners.token_a, None).await?;

    assert_eq!(again.status, StatusCode::NOT_FOUND);
    assert_eq!(again.body["code"], "NOT_FOUND");
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn another_owner_neither_sees_nor_touches_the_folders(pool: PgPool) -> TestResult {
    let owners = owners(&pool).await?;
    let id = create_folder(&owners.router, &owners.token_a, "Ravenloft", None).await?;
    let uri = format!("/folders/{id}");
    let rename = json!({"name": "Invadida"});

    let patched = call(
        &owners,
        (Method::PATCH, &uri),
        &owners.token_b,
        Some(rename),
    )
    .await?;
    let deleted = call(&owners, (Method::DELETE, &uri), &owners.token_b, None).await?;

    assert_eq!(
        (patched.status, deleted.status),
        (StatusCode::NOT_FOUND, StatusCode::NOT_FOUND)
    );
    assert_eq!(
        listed(&owners, &owners.token_b).await?["folders"],
        json!([])
    );
    assert_eq!(trash_marks(&pool, "folders", &id).await?, (None, None));
    assert_eq!(
        listed(&owners, &owners.token_a).await?["folders"][0]["name"],
        "Ravenloft"
    );
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn another_owner_cannot_create_inside_the_folder(pool: PgPool) -> TestResult {
    let owners = owners(&pool).await?;
    let id = create_folder(&owners.router, &owners.token_a, "Ravenloft", None).await?;

    let body = json!({"name": "Intrusa", "parent_id": id});
    let reply = call(
        &owners,
        (Method::POST, "/folders"),
        &owners.token_b,
        Some(body),
    )
    .await?;

    assert_eq!(reply.status, StatusCode::NOT_FOUND);
    assert_eq!(reply.body["code"], "NOT_FOUND");
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn bodies_out_of_shape_are_400(pool: PgPool) -> TestResult {
    let owners = owners(&pool).await?;
    let id = create_folder(&owners.router, &owners.token_a, "Ravenloft", None).await?;
    let uri = format!("/folders/{id}");

    let unknown = json!({"name": "A", "parent_id": null, "owner_id": "x"});
    let created = call(
        &owners,
        (Method::POST, "/folders"),
        &owners.token_a,
        Some(unknown),
    )
    .await?;
    let empty = call(
        &owners,
        (Method::PATCH, &uri),
        &owners.token_a,
        Some(json!({})),
    )
    .await?;

    assert_eq!(
        (created.status, empty.status),
        (StatusCode::BAD_REQUEST, StatusCode::BAD_REQUEST)
    );
    assert_eq!(created.body["code"], "INVALID_BODY");
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn without_a_token_every_route_is_401(pool: PgPool) -> TestResult {
    let owners = owners(&pool).await?;
    let uri = format!("/folders/{}", Uuid::now_v7());

    for (method, path) in [(Method::GET, "/folders"), (Method::DELETE, uri.as_str())] {
        let reply = send(&owners.router, json_request(method, path, None, None)?).await?;
        assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    }
    Ok(())
}
