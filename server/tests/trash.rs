//! `/trash` pelo `Router` real contra o Postgres: a lista com o que a pasta levou e
//! o prazo, restaurar (a pasta com tudo, o órfão na raiz), apagar de vez com a
//! subárvore e as tags, esvaziar e o isolamento por dono.

mod support;

use std::sync::Arc;

use axum::http::{Method, StatusCode};
use serde_json::Value;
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
const THIRTY_DAYS_MS: i64 = 30 * 24 * 60 * 60 * 1000;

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
    async fn call(&self, method: Method, uri: &str, token: &str) -> Result<Reply, SupportError> {
        let request = json_request(method, uri, Some(token), None)?;
        send(&self.owners.router, request).await
    }

    fn a(&self) -> &str {
        &self.owners.token_a
    }

    fn b(&self) -> &str {
        &self.owners.token_b
    }

    async fn folder_of_a(&self, name: &str, parent: Option<&str>) -> Result<String, SupportError> {
        create_folder(&self.owners.router, self.a(), name, parent).await
    }

    async fn map_of_a(&self, name: &str, folder: Option<&str>) -> Result<String, SupportError> {
        create_map(&self.owners.router, self.a(), name, folder).await
    }

    /// `DELETE /{kind}s/{id}` como A, um minuto depois do último.
    async fn trash_as_a(&self, kind: &str, id: &str) -> TestResult {
        self.clock.advance(Duration::minutes(1));
        let reply = self
            .call(Method::DELETE, &format!("/{kind}s/{id}"), self.a())
            .await?;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.body);
        Ok(())
    }

    async fn trash_items(&self, token: &str) -> Result<Vec<Value>, SupportError> {
        let reply = self.call(Method::GET, "/trash", token).await?;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
        let items = reply.body["items"]
            .as_array()
            .ok_or("trash without items")?;
        Ok(items.clone())
    }

    async fn map_names(&self, folder: &str) -> Result<Vec<String>, SupportError> {
        let reply = self
            .call(Method::GET, &format!("/maps?folder={folder}"), self.a())
            .await?;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
        let maps = reply.body["maps"].as_array().ok_or("list without maps")?;
        Ok(maps
            .iter()
            .filter_map(|map| map["name"].as_str().map(str::to_owned))
            .collect())
    }
}

fn names(items: &[Value]) -> Vec<&str> {
    items
        .iter()
        .filter_map(|item| item["name"].as_str())
        .collect()
}

async fn count_rows(pool: &PgPool, table: &str) -> Result<i64, SupportError> {
    let statement = format!("SELECT count(*) FROM {table}");
    Ok(sqlx::query_scalar(sqlx::AssertSqlSafe(statement))
        .fetch_one(pool)
        .await?)
}

async fn tag_map(pool: &PgPool, map: &str, tag: &str) -> TestResult {
    let tag_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO tags (id, owner_id, name) SELECT $1, id, $2 FROM users WHERE username = 'mestre'",
    )
    .bind(tag_id)
    .bind(tag)
    .execute(pool)
    .await?;
    sqlx::query("INSERT INTO map_tags (map_id, tag_id) VALUES ($1, $2)")
        .bind(Uuid::parse_str(map)?)
        .bind(tag_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// A pasta P com 2 mapas foi para a lixeira depois do mapa M, da raiz.
async fn map_then_folder_with_two_maps(lib: &Library) -> Result<(String, String), SupportError> {
    let lone = lib.map_of_a("Ponte de Tser", None).await?;
    let folder = lib.folder_of_a("Castelo Ravenloft", None).await?;
    lib.map_of_a("Cripta", Some(&folder)).await?;
    lib.map_of_a("Torre", Some(&folder)).await?;
    lib.trash_as_a("map", &lone).await?;
    lib.trash_as_a("folder", &folder).await?;
    Ok((lone, folder))
}

#[sqlx::test]
async fn list_shows_direct_items_newest_first_with_contents_and_purge(pool: PgPool) -> TestResult {
    let lib = library(&pool).await?;
    map_then_folder_with_two_maps(&lib).await?;

    let items = lib.trash_items(lib.a()).await?;

    assert_eq!(names(&items), ["Castelo Ravenloft", "Ponte de Tser"]);
    assert_eq!(items[0]["kind"], "folder");
    assert_eq!(items[0]["contents"]["maps"], 2);
    assert_eq!(items[0]["contents"]["folders"], 0);
    assert_eq!(items[1]["kind"], "map");
    assert!(items[1]["preview"].is_object(), "{}", items[1]);
    for item in &items {
        let deleted = item["deleted_at"].as_i64().ok_or("no deleted_at")?;
        assert_eq!(item["purge_at"].as_i64(), Some(deleted + THIRTY_DAYS_MS));
    }
    Ok(())
}

#[sqlx::test]
async fn restoring_the_folder_brings_its_maps_back(pool: PgPool) -> TestResult {
    let lib = library(&pool).await?;
    let (_, folder) = map_then_folder_with_two_maps(&lib).await?;

    let uri = format!("/trash/folder/{folder}/restore");
    let reply = lib.call(Method::POST, &uri, lib.a()).await?;

    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    assert_eq!(reply.body["restored_to"], "original");
    let mut back = lib.map_names(&folder).await?;
    back.sort();
    assert_eq!(back, ["Cripta", "Torre"]);
    assert_eq!(names(&lib.trash_items(lib.a()).await?), ["Ponte de Tser"]);
    Ok(())
}

#[sqlx::test]
async fn restoring_an_orphan_goes_to_root(pool: PgPool) -> TestResult {
    let lib = library(&pool).await?;
    let estradas = lib.folder_of_a("Estradas", None).await?;
    let bridge = lib.map_of_a("Ponte de Tser", Some(&estradas)).await?;
    lib.trash_as_a("map", &bridge).await?;
    lib.trash_as_a("folder", &estradas).await?;

    let uri = format!("/trash/map/{bridge}/restore");
    let reply = lib.call(Method::POST, &uri, lib.a()).await?;

    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    assert_eq!(reply.body["restored_to"], "root");
    assert_eq!(lib.map_names("root").await?, ["Ponte de Tser"]);
    assert_eq!(names(&lib.trash_items(lib.a()).await?), ["Estradas"]);
    Ok(())
}

#[sqlx::test]
async fn purging_the_folder_takes_subfolders_maps_and_tags(pool: PgPool) -> TestResult {
    let lib = library(&pool).await?;
    let top = lib.folder_of_a("Ravenloft", None).await?;
    let child = lib.folder_of_a("Vilarejo", Some(&top)).await?;
    let grandchild = lib.folder_of_a("Igreja", Some(&child)).await?;
    let deep = lib.map_of_a("Cripta", Some(&grandchild)).await?;
    lib.map_of_a("Taverna", Some(&child)).await?;
    tag_map(&pool, &deep, "masmorra").await?;
    // Apagado direto antes da pasta: fica na lixeira, solto na raiz.
    let early = lib.map_of_a("Moinho", Some(&child)).await?;
    lib.trash_as_a("map", &early).await?;
    lib.trash_as_a("folder", &top).await?;

    let uri = format!("/trash/folder/{top}");
    let reply = lib.call(Method::DELETE, &uri, lib.a()).await?;

    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.body);
    assert_eq!(count_rows(&pool, "folders").await?, 0);
    assert_eq!(count_rows(&pool, "map_tags").await?, 0);
    assert_eq!(count_rows(&pool, "maps").await?, 1);
    let items = lib.trash_items(lib.a()).await?;
    assert_eq!(names(&items), ["Moinho"]);
    assert_eq!(items[0]["origin"], Value::Null);
    Ok(())
}

#[sqlx::test]
async fn purging_twice_is_not_found(pool: PgPool) -> TestResult {
    let lib = library(&pool).await?;
    let (lone, _) = map_then_folder_with_two_maps(&lib).await?;
    let uri = format!("/trash/map/{lone}");
    lib.call(Method::DELETE, &uri, lib.a()).await?;

    let again = lib.call(Method::DELETE, &uri, lib.a()).await?;

    assert_eq!(again.status, StatusCode::NOT_FOUND);
    assert_eq!(again.body["code"], "NOT_FOUND");
    Ok(())
}

#[sqlx::test]
async fn emptying_leaves_nothing(pool: PgPool) -> TestResult {
    let lib = library(&pool).await?;
    map_then_folder_with_two_maps(&lib).await?;
    let outer = lib.folder_of_a("Fora", None).await?;
    let inner = lib.folder_of_a("Dentro", Some(&outer)).await?;
    lib.trash_as_a("folder", &inner).await?;
    lib.trash_as_a("folder", &outer).await?;

    let reply = lib.call(Method::DELETE, "/trash", lib.a()).await?;

    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.body);
    assert_eq!(lib.trash_items(lib.a()).await?, Vec::<Value>::new());
    assert_eq!(count_rows(&pool, "folders").await?, 0);
    assert_eq!(count_rows(&pool, "maps").await?, 0);
    Ok(())
}

#[sqlx::test]
async fn another_owner_neither_sees_nor_touches_the_trash(pool: PgPool) -> TestResult {
    let lib = library(&pool).await?;
    let (lone, folder) = map_then_folder_with_two_maps(&lib).await?;

    let seen = lib.trash_items(lib.b()).await?;
    let restore = format!("/trash/folder/{folder}/restore");
    let restored = lib.call(Method::POST, &restore, lib.b()).await?;
    let purged = lib
        .call(Method::DELETE, &format!("/trash/map/{lone}"), lib.b())
        .await?;
    let emptied = lib.call(Method::DELETE, "/trash", lib.b()).await?;

    assert_eq!(seen, Vec::<Value>::new());
    assert_eq!(restored.status, StatusCode::NOT_FOUND);
    assert_eq!(purged.status, StatusCode::NOT_FOUND);
    assert_eq!(emptied.status, StatusCode::NO_CONTENT);
    let left = lib.trash_items(lib.a()).await?;
    assert_eq!(names(&left), ["Castelo Ravenloft", "Ponte de Tser"]);
    Ok(())
}

#[sqlx::test]
async fn restoring_a_live_item_is_not_found(pool: PgPool) -> TestResult {
    let lib = library(&pool).await?;
    let live = lib.map_of_a("Taverna", None).await?;

    let uri = format!("/trash/map/{live}/restore");
    let reply = lib.call(Method::POST, &uri, lib.a()).await?;

    assert_eq!(reply.status, StatusCode::NOT_FOUND);
    assert_eq!(lib.map_names("root").await?, ["Taverna"]);
    Ok(())
}

#[sqlx::test]
async fn unknown_kind_is_400_and_non_uuid_is_404(pool: PgPool) -> TestResult {
    let lib = library(&pool).await?;

    let tag = lib
        .call(
            Method::DELETE,
            &format!("/trash/tag/{}", Uuid::now_v7()),
            lib.a(),
        )
        .await?;
    let garbage = lib.call(Method::DELETE, "/trash/map/abc", lib.a()).await?;

    assert_eq!(tag.status, StatusCode::BAD_REQUEST);
    assert_eq!(tag.body["code"], "INVALID_BODY");
    assert_eq!(garbage.status, StatusCode::NOT_FOUND);
    Ok(())
}

#[sqlx::test]
async fn without_token_is_401(pool: PgPool) -> TestResult {
    let lib = library(&pool).await?;

    let request = json_request(Method::GET, "/trash", None, None)?;
    let reply = send(&lib.owners.router, request).await?;

    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    Ok(())
}
