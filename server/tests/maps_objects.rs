//! `PUT /maps/{id}/document` com a camada de Objetos (schema 8): salvar e ler
//! objetos do set e importados, a recusa do core e o isolamento por dono.

mod support;

use std::sync::Arc;

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use support::{
    FakeClock, Reply, SupportError, TwoOwners, create_map, json_request, send, two_owners,
};
use time::macros::datetime;
use uuid::Uuid;

type TestResult = Result<(), SupportError>;

struct Library {
    owners: TwoOwners,
}

async fn library(pool: &PgPool) -> Result<Library, SupportError> {
    let clock = Arc::new(FakeClock::new(datetime!(2026-12-07 10:00 UTC)));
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

fn object(id: u8, asset: &Value, scale: f64) -> Value {
    json!({
        "id": format!("00000000-0000-7000-8000-0000000000f{id}"),
        "asset": asset,
        "position": [4.0, 4.5],
        "size": {"width": 2.0, "height": 1.0},
        "rotation": 90.0,
        "scale": scale,
        "flip_x": true,
        "flip_y": false,
        "light": null,
        "blocks_light": false
    })
}

fn furniture() -> Value {
    json!([
        object(1, &json!({"kind": "builtin", "id": "barril"}), 1.5),
        object(2, &json!({"kind": "upload", "hash": "ab".repeat(32)}), 1.0)
    ])
}

fn layer(id: u8, name: &str, content: &Value) -> Value {
    json!({
        "id": format!("00000000-0000-7000-8000-00000000000{id}"),
        "name": name, "visible": true, "locked": false, "opacity": 1.0, "content": content
    })
}

fn document_with(objects: &Value) -> Value {
    json!({
        "schema_version": 8,
        "name": "Cripta",
        "grid": {"color": "#000000", "opacity": 0.25, "thickness": 0.02, "style": "line", "visible": true},
        "background": "#d9cfb8",
        "lighting": {"enabled": false, "ambient": {"color": "#1b2440", "darkness": 0.7}},
        "layers": [
            layer(1, "Chão", &json!({"kind": "floor", "shapes": []})),
            layer(3, "Objetos", &json!({"kind": "objects", "objects": objects}))
        ]
    })
}

fn body(doc_version: u64, document: &Value) -> Value {
    json!({"doc_version": doc_version, "document": document})
}

#[sqlx::test]
async fn map_with_objects_is_saved_and_opened_unchanged(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a().await?;
    let token = library.owners.token_a.clone();
    let document = document_with(&furniture());

    let saved = library.save(&map, &token, body(1, &document)).await?;
    let opened = library.open_as(&map, &token).await?;

    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
    assert_eq!(opened.body["document"], document);
    Ok(())
}

// O corpo só leva o código; a mensagem do core com o valor é provada no `daidalos-api`.
#[sqlx::test]
async fn object_scale_11_is_400_and_saves_nothing(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a().await?;
    let token = library.owners.token_a.clone();
    let huge = json!([object(1, &json!({"kind": "builtin", "id": "barril"}), 11.0)]);
    let before = library.open_as(&map, &token).await?;

    let refused = library
        .save(&map, &token, body(1, &document_with(&huge)))
        .await?;
    let after = library.open_as(&map, &token).await?;

    assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{}", refused.body);
    assert_eq!(refused.body, json!({"code": "INVALID_BODY"}));
    assert_eq!(after.body, before.body);
    Ok(())
}

#[sqlx::test]
async fn schema_5_document_in_the_database_opens_as_schema_8(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a().await?;
    let mut old = document_with(&json!([]));
    old["schema_version"] = json!(5);
    let lighting = old.as_object_mut().and_then(|map| map.remove("lighting"));
    old["layers"] = json!([old["layers"][0].clone()]);
    sqlx::query("UPDATE maps SET document = $2::jsonb, schema_version = 5 WHERE id = $1")
        .bind(Uuid::parse_str(&map)?)
        .bind(old.to_string())
        .execute(&pool)
        .await?;

    let opened = library.open_as(&map, &library.owners.token_a).await?;

    assert_eq!(opened.status, StatusCode::OK, "{}", opened.body);
    old["schema_version"] = json!(8);
    old["lighting"] = lighting.unwrap_or_default();
    assert_eq!(opened.body["document"], old);
    Ok(())
}

#[sqlx::test]
async fn objects_document_with_an_old_version_is_409(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a().await?;
    let token = library.owners.token_a.clone();
    let document = document_with(&furniture());
    library.save(&map, &token, body(1, &document)).await?;

    let stale = library
        .save(&map, &token, body(1, &document_with(&json!([]))))
        .await?;
    let opened = library.open_as(&map, &token).await?;

    assert_eq!(stale.status, StatusCode::CONFLICT, "{}", stale.body);
    assert_eq!(stale.body, json!({"code": "DOC_VERSION_CONFLICT"}));
    assert_eq!(opened.body["document"], document);
    Ok(())
}

#[sqlx::test]
async fn another_owner_neither_reads_nor_saves_an_objects_map(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a().await?;
    let document = document_with(&furniture());
    library
        .save(&map, &library.owners.token_a, body(1, &document))
        .await?;

    let read = library.open_as(&map, &library.owners.token_b).await?;
    let saved = library
        .save(
            &map,
            &library.owners.token_b,
            body(2, &document_with(&json!([]))),
        )
        .await?;
    let kept = library.open_as(&map, &library.owners.token_a).await?;

    assert_eq!(read.status, StatusCode::NOT_FOUND, "{}", read.body);
    assert_eq!(saved.status, StatusCode::NOT_FOUND, "{}", saved.body);
    assert_eq!(kept.body["document"], document);
    Ok(())
}
