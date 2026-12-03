//! `/tags` e `PUT /maps/{id}/tags` pelo `Router` real contra o Postgres: criar e
//! listar com contagem, nome sem caixa, renomear, apagar sem apagar mapa, o
//! conjunto de tags do mapa e o isolamento por dono.

mod support;

use std::sync::Arc;

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use support::{
    FakeClock, Reply, SupportError, TwoOwners, create_map, create_tag, json_request, send,
    two_owners,
};
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

type TestResult = Result<(), SupportError>;

const START: OffsetDateTime = datetime!(2026-12-02 10:00 UTC);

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

    async fn as_a(
        &self,
        method: Method,
        uri: &str,
        body: Option<Value>,
    ) -> Result<Reply, SupportError> {
        let token = self.owners.token_a.clone();
        self.call((method, uri), &token, body).await
    }

    async fn as_b(
        &self,
        method: Method,
        uri: &str,
        body: Option<Value>,
    ) -> Result<Reply, SupportError> {
        let token = self.owners.token_b.clone();
        self.call((method, uri), &token, body).await
    }

    async fn tag_of_a(&self, name: &str) -> Result<String, SupportError> {
        create_tag(&self.owners.router, &self.owners.token_a, name).await
    }

    async fn map_of_a(&self, name: &str) -> Result<String, SupportError> {
        create_map(&self.owners.router, &self.owners.token_a, name, None).await
    }

    async fn set_tags_of_a(&self, map: &str, tags: &[&str]) -> Result<Reply, SupportError> {
        let uri = format!("/maps/{map}/tags");
        self.as_a(Method::PUT, &uri, Some(json!({"tag_ids": tags})))
            .await
    }

    /// `(nome, map_count)` de cada tag do dono A, na ordem da resposta.
    async fn counts_of_a(&self) -> Result<Vec<(String, u64)>, SupportError> {
        let reply = self.as_a(Method::GET, "/tags", None).await?;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
        let tags = reply.body["tags"].as_array().ok_or("list without tags")?;
        Ok(tags
            .iter()
            .map(|tag| {
                let name = tag["name"].as_str().unwrap_or_default().to_owned();
                (name, tag["map_count"].as_u64().unwrap_or(u64::MAX))
            })
            .collect())
    }
}

fn tag_names(summary: &Value) -> Vec<String> {
    summary["tags"]
        .as_array()
        .map(|tags| {
            tags.iter()
                .filter_map(|tag| tag["name"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn names_in(reply: &Reply) -> Vec<String> {
    reply.body["maps"]
        .as_array()
        .map(|maps| {
            maps.iter()
                .filter_map(|map| map["name"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

async fn links_of(pool: &PgPool, map: &str) -> Result<i64, SupportError> {
    let count = sqlx::query_scalar("SELECT count(*) FROM map_tags WHERE map_id = $1")
        .bind(Uuid::parse_str(map)?)
        .fetch_one(pool)
        .await?;
    Ok(count)
}

#[sqlx::test]
async fn create_then_set_counts_each_tag_once(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let created = library
        .as_a(Method::POST, "/tags", Some(json!({"name": "Masmorra"})))
        .await?;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    assert_eq!(created.body["map_count"], 0);
    assert_eq!(library.counts_of_a().await?, [("Masmorra".into(), 0)]);
    let dungeon = created.body["id"].as_str().ok_or("no id")?.to_owned();
    let city = library.tag_of_a("cidade").await?;
    let map = library.map_of_a("Cripta").await?;

    let reply = library.set_tags_of_a(&map, &[&dungeon, &city]).await?;

    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    assert_eq!(tag_names(&reply.body), ["cidade", "Masmorra"]);
    assert_eq!(reply.body["doc_version"], 1);
    assert_eq!(
        library.counts_of_a().await?,
        [("cidade".into(), 1), ("Masmorra".into(), 1)]
    );
    Ok(())
}

#[sqlx::test]
async fn a_second_put_replaces_the_set_and_moves_updated_at(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let dungeon = library.tag_of_a("masmorra").await?;
    let city = library.tag_of_a("cidade").await?;
    let map = library.map_of_a("Cripta").await?;
    library.set_tags_of_a(&map, &[&dungeon, &city]).await?;
    library.clock.advance(Duration::hours(1));

    let reply = library.set_tags_of_a(&map, &[&city]).await?;

    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    assert_eq!(tag_names(&reply.body), ["cidade"]);
    let edited = (START + Duration::hours(1)).unix_timestamp() * 1000;
    assert_eq!(reply.body["updated_at"], edited);
    assert_eq!(links_of(&pool, &map).await?, 1);
    Ok(())
}

#[sqlx::test]
async fn same_name_in_another_case_is_409(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    library.tag_of_a("masmorra").await?;

    let reply = library
        .as_a(Method::POST, "/tags", Some(json!({"name": "MASMORRA"})))
        .await?;

    assert_eq!(reply.status, StatusCode::CONFLICT, "{}", reply.body);
    assert_eq!(reply.body["code"], "TAG_EXISTS");
    Ok(())
}

#[sqlx::test]
async fn renaming_into_another_is_409_and_case_only_passes(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let dungeon = library.tag_of_a("masmorra").await?;
    let city = library.tag_of_a("cidade").await?;

    let clash = library
        .as_a(
            Method::PATCH,
            &format!("/tags/{city}"),
            Some(json!({"name": "Masmorra"})),
        )
        .await?;
    let case = library
        .as_a(
            Method::PATCH,
            &format!("/tags/{dungeon}"),
            Some(json!({"name": "Masmorra"})),
        )
        .await?;

    assert_eq!(clash.status, StatusCode::CONFLICT, "{}", clash.body);
    assert_eq!(clash.body["code"], "TAG_EXISTS");
    assert_eq!(case.status, StatusCode::OK, "{}", case.body);
    assert_eq!(case.body["name"], "Masmorra");
    assert_eq!(case.body["id"], dungeon.as_str());
    assert_eq!(
        library.counts_of_a().await?,
        [("cidade".into(), 0), ("Masmorra".into(), 0)]
    );
    Ok(())
}

#[sqlx::test]
async fn delete_takes_the_tag_off_the_map_and_keeps_the_map(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let dungeon = library.tag_of_a("masmorra").await?;
    let map = library.map_of_a("Cripta").await?;
    library.set_tags_of_a(&map, &[&dungeon]).await?;

    let deleted = library
        .as_a(Method::DELETE, &format!("/tags/{dungeon}"), None)
        .await?;

    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
    let root = library.as_a(Method::GET, "/maps?folder=root", None).await?;
    assert_eq!(names_in(&root), ["Cripta"]);
    assert_eq!(tag_names(&root.body["maps"][0]), Vec::<String>::new());
    assert_eq!(library.counts_of_a().await?, []);
    Ok(())
}

#[sqlx::test]
async fn maps_by_tag_lists_only_the_tagged(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let dungeon = library.tag_of_a("masmorra").await?;
    let crypt = library.map_of_a("Cripta").await?;
    library.map_of_a("Taverna").await?;
    library.set_tags_of_a(&crypt, &[&dungeon]).await?;

    let reply = library
        .as_a(Method::GET, &format!("/maps?tag={dungeon}"), None)
        .await?;

    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    assert_eq!(names_in(&reply), ["Cripta"]);
    Ok(())
}

#[sqlx::test]
async fn a_trashed_map_does_not_count_nor_take_tags(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let dungeon = library.tag_of_a("masmorra").await?;
    let crypt = library.map_of_a("Cripta").await?;
    let tavern = library.map_of_a("Taverna").await?;
    library.set_tags_of_a(&crypt, &[&dungeon]).await?;
    library.set_tags_of_a(&tavern, &[&dungeon]).await?;

    library
        .as_a(Method::DELETE, &format!("/maps/{tavern}"), None)
        .await?;

    assert_eq!(library.counts_of_a().await?, [("masmorra".into(), 1)]);
    let trashed = library.set_tags_of_a(&tavern, &[]).await?;
    assert_eq!(trashed.status, StatusCode::NOT_FOUND, "{}", trashed.body);
    Ok(())
}

#[sqlx::test]
async fn another_owner_gets_404_and_nothing_changes(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let dungeon = library.tag_of_a("masmorra").await?;
    let map = library.map_of_a("Cripta").await?;
    library.set_tags_of_a(&map, &[&dungeon]).await?;
    let tag_uri = format!("/tags/{dungeon}");

    let listed = library.as_b(Method::GET, "/tags", None).await?;
    let renamed = library
        .as_b(Method::PATCH, &tag_uri, Some(json!({"name": "minha"})))
        .await?;
    let deleted = library.as_b(Method::DELETE, &tag_uri, None).await?;
    let put = library
        .as_b(
            Method::PUT,
            &format!("/maps/{map}/tags"),
            Some(json!({"tag_ids": []})),
        )
        .await?;

    assert_eq!(listed.body["tags"], json!([]));
    assert_eq!(renamed.status, StatusCode::NOT_FOUND, "{}", renamed.body);
    assert_eq!(deleted.status, StatusCode::NOT_FOUND, "{}", deleted.body);
    assert_eq!(put.status, StatusCode::NOT_FOUND, "{}", put.body);
    assert_eq!(library.counts_of_a().await?, [("masmorra".into(), 1)]);
    Ok(())
}

#[sqlx::test]
async fn a_tag_of_another_owner_is_404_and_the_map_keeps_its_tags(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let dungeon = library.tag_of_a("masmorra").await?;
    let map = library.map_of_a("Cripta").await?;
    library.set_tags_of_a(&map, &[&dungeon]).await?;
    let foreign = create_tag(&library.owners.router, &library.owners.token_b, "masmorra").await?;

    let reply = library.set_tags_of_a(&map, &[&dungeon, &foreign]).await?;

    assert_eq!(reply.status, StatusCode::NOT_FOUND, "{}", reply.body);
    assert_eq!(reply.body["code"], "NOT_FOUND");
    assert_eq!(links_of(&pool, &map).await?, 1);
    Ok(())
}

#[sqlx::test]
async fn bad_ids_and_bodies_are_refused(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a("Cripta").await?;
    let too_many: Vec<String> = (0..21).map(|_| Uuid::now_v7().to_string()).collect();

    let not_uuid = library
        .as_a(Method::PATCH, "/tags/masmorra", Some(json!({"name": "x"})))
        .await?;
    let over = library
        .as_a(
            Method::PUT,
            &format!("/maps/{map}/tags"),
            Some(json!({"tag_ids": too_many})),
        )
        .await?;
    let unknown = library
        .as_a(
            Method::POST,
            "/tags",
            Some(json!({"name": "x", "color": "red"})),
        )
        .await?;

    assert_eq!(not_uuid.status, StatusCode::NOT_FOUND, "{}", not_uuid.body);
    assert_eq!(over.status, StatusCode::BAD_REQUEST, "{}", over.body);
    assert_eq!(over.body["code"], "INVALID_BODY");
    assert_eq!(unknown.status, StatusCode::BAD_REQUEST, "{}", unknown.body);
    Ok(())
}

#[sqlx::test]
async fn without_token_is_401(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;

    let request = json_request(Method::GET, "/tags", None, None)?;
    let reply = send(&library.owners.router, request).await?;

    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    Ok(())
}
