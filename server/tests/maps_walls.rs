//! `PUT /maps/{id}/document` com a camada de Paredes (schema 7): salvar e ler
//! paredes com porta e janela, as recusas do core e o isolamento por dono.

mod support;

use std::sync::Arc;

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use support::{
    FakeClock, Reply, SupportError, TwoOwners, create_map, json_request, send, two_owners,
};
use time::macros::datetime;

type TestResult = Result<(), SupportError>;

struct Library {
    owners: TwoOwners,
}

async fn library(pool: &PgPool) -> Result<Library, SupportError> {
    let clock = Arc::new(FakeClock::new(datetime!(2026-12-06 10:00 UTC)));
    Ok(Library {
        owners: two_owners(pool, clock).await?,
    })
}

impl Library {
    async fn map_of_a(&self) -> Result<String, SupportError> {
        create_map(&self.owners.router, &self.owners.token_a, "Cripta", None).await
    }

    async fn call(
        &self,
        (method, uri): (Method, &str),
        token: &str,
        body: Option<Value>,
    ) -> Result<Reply, SupportError> {
        let request = json_request(method, uri, Some(token), body.as_ref())?;
        send(&self.owners.router, request).await
    }

    async fn save(&self, map: &str, token: &str, body: Value) -> Result<Reply, SupportError> {
        let uri = format!("/maps/{map}/document");
        self.call((Method::PUT, &uri), token, Some(body)).await
    }

    async fn open_as(&self, map: &str, token: &str) -> Result<Reply, SupportError> {
        self.call((Method::GET, &format!("/maps/{map}")), token, None)
            .await
    }
}

fn opening(id: u8, kind: &str, (center, width): (f64, f64)) -> Value {
    json!({
        "id": format!("00000000-0000-7000-8000-0000000000e{id}"),
        "kind": kind, "segment": 0, "center": center, "width": width
    })
}

fn wall(id: u8, thickness: f64, openings: &Value) -> Value {
    json!({
        "id": format!("00000000-0000-7000-8000-0000000000d{id}"),
        "points": [[2.0, 2.0], [4.0, 2.0]],
        "closed": false,
        "thickness": thickness,
        "paint": {"kind": "color", "color": "#5b564d"},
        "openings": openings
    })
}

fn document_with(walls: &Value) -> Value {
    json!({
        "schema_version": 7,
        "name": "Cripta",
        "grid": {"color": "#000000", "opacity": 0.25, "thickness": 0.02, "style": "line", "visible": true},
        "background": "#d9cfb8",
        "lighting": {"enabled": false, "ambient": {"color": "#1b2440", "darkness": 0.7}},
        "layers": [
            {"id": "00000000-0000-7000-8000-000000000001", "name": "Chão", "visible": true,
             "locked": false, "opacity": 1.0, "content": {"kind": "floor", "shapes": []}},
            {"id": "00000000-0000-7000-8000-000000000002", "name": "Paredes", "visible": true,
             "locked": false, "opacity": 1.0, "content": {"kind": "walls", "walls": walls}}
        ]
    })
}

fn body(doc_version: u64, document: &Value) -> Value {
    json!({"doc_version": doc_version, "document": document})
}

fn hall() -> Value {
    json!([wall(
        1,
        0.2,
        &json!([
            opening(1, "door", (0.3, 1.0)),
            opening(2, "window", (0.8, 0.5))
        ])
    )])
}

#[sqlx::test]
async fn wall_with_a_door_and_a_window_is_saved_and_opened_unchanged(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a().await?;
    let token = library.owners.token_a.clone();
    let document = document_with(&hall());

    let saved = library.save(&map, &token, body(1, &document)).await?;
    let opened = library.open_as(&map, &token).await?;

    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
    assert_eq!(opened.body["document"], document);
    Ok(())
}

#[sqlx::test]
async fn new_map_opens_with_floor_walls_objects_and_lighting_layers(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a().await?;

    let opened = library.open_as(&map, &library.owners.token_a).await?;

    let kinds: Vec<&Value> = opened.body["document"]["layers"]
        .as_array()
        .ok_or("no layers")?
        .iter()
        .map(|layer| &layer["content"]["kind"])
        .collect();
    let expected = ["floor", "walls", "objects", "lighting"].map(|kind| json!(kind));
    assert_eq!(kinds, expected.iter().collect::<Vec<_>>());
    Ok(())
}

#[sqlx::test]
async fn schema_4_document_from_an_old_app_returns_as_schema_7(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a().await?;
    let mut old = document_with(&json!([]));
    old["schema_version"] = json!(4);
    old["layers"] = json!([old["layers"][0].clone()]);

    let saved = library
        .save(&map, &library.owners.token_a, body(1, &old))
        .await?;
    let opened = library.open_as(&map, &library.owners.token_a).await?;

    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
    assert_eq!(opened.body["document"]["schema_version"], 7);
    Ok(())
}

async fn assert_refused(pool: PgPool, walls: Value) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a().await?;

    let refused = library
        .save(
            &map,
            &library.owners.token_a,
            body(1, &document_with(&walls)),
        )
        .await?;

    assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{}", refused.body);
    assert_eq!(refused.body, json!({"code": "INVALID_BODY"}));
    let opened = library.open_as(&map, &library.owners.token_a).await?;
    assert_eq!(opened.body["summary"]["doc_version"], 1);
    Ok(())
}

#[sqlx::test]
async fn opening_wider_than_its_segment_is_400(pool: PgPool) -> TestResult {
    assert_refused(
        pool,
        json!([wall(1, 0.2, &json!([opening(1, "door", (0.5, 3.0))]))]),
    )
    .await
}

#[sqlx::test]
async fn thickness_1_5_is_400(pool: PgPool) -> TestResult {
    assert_refused(pool, json!([wall(1, 1.5, &json!([]))])).await
}

#[sqlx::test]
async fn repeated_wall_id_is_400(pool: PgPool) -> TestResult {
    let twin = wall(1, 0.2, &json!([]));
    assert_refused(pool, json!([twin.clone(), twin])).await
}

#[sqlx::test]
async fn another_owner_neither_reads_nor_saves_a_walls_map(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a().await?;
    let document = document_with(&hall());
    library
        .save(&map, &library.owners.token_a, body(1, &document))
        .await?;

    let read = library.open_as(&map, &library.owners.token_b).await?;
    let saved = library
        .save(&map, &library.owners.token_b, body(2, &document))
        .await?;

    assert_eq!(read.status, StatusCode::NOT_FOUND, "{}", read.body);
    assert_eq!(saved.status, StatusCode::NOT_FOUND, "{}", saved.body);
    Ok(())
}

#[sqlx::test]
async fn walls_document_with_an_old_version_is_409(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a().await?;
    let token = library.owners.token_a.clone();
    let document = document_with(&hall());
    library.save(&map, &token, body(1, &document)).await?;

    let stale = library.save(&map, &token, body(1, &document)).await?;

    assert_eq!(stale.status, StatusCode::CONFLICT, "{}", stale.body);
    assert_eq!(stale.body, json!({"code": "DOC_VERSION_CONFLICT"}));
    Ok(())
}
