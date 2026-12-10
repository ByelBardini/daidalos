//! `PUT /maps/{id}/document` com iluminação (schema 7): salvar e ler luzes,
//! área e objeto aceso, a recusa do core e o isolamento por dono.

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
    let clock = Arc::new(FakeClock::new(datetime!(2026-12-08 10:00 UTC)));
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

fn source(radius: f64) -> Value {
    json!({"color": "#ffb45c", "intensity": 0.5, "radius": radius, "softness": 0.5})
}

fn layer(id: u8, name: &str, content: &Value) -> Value {
    json!({
        "id": format!("00000000-0000-7000-8000-00000000000{id}"),
        "name": name, "visible": true, "locked": false, "opacity": 1.0, "content": content
    })
}

fn torch_object() -> Value {
    json!({
        "id": "00000000-0000-7000-8000-0000000000f1",
        "asset": {"kind": "builtin", "id": "tocha"},
        "position": [4.0, 4.5], "size": {"width": 1.0, "height": 1.0},
        "rotation": 0.0, "scale": 1.0, "flip_x": false, "flip_y": false,
        "light": source(6.0), "blocks_light": true
    })
}

fn lighting_content(radius: f64) -> Value {
    json!({
        "kind": "lighting",
        "lights": [{
            "id": "00000000-0000-7000-8000-0000000000e1",
            "position": [2.0, 3.0],
            "source": source(radius)
        }],
        "areas": [{
            "id": "00000000-0000-7000-8000-0000000000d1",
            "geometry": {"kind": "rect", "min": [1.0, 1.0], "max": [9.0, 7.0]},
            "effect": {"kind": "magic_darkness"}
        }]
    })
}

fn document_with(radius: f64) -> Value {
    json!({
        "schema_version": 7,
        "name": "Cripta",
        "grid": {"color": "#000000", "opacity": 0.25, "thickness": 0.02, "style": "line", "visible": true},
        "background": "#d9cfb8",
        "lighting": {"enabled": true, "ambient": {"color": "#000000", "darkness": 0.5}},
        "layers": [
            layer(3, "Objetos", &json!({"kind": "objects", "objects": [torch_object()]})),
            layer(4, "Iluminação", &lighting_content(radius))
        ]
    })
}

fn body(doc_version: u64, document: &Value) -> Value {
    json!({"doc_version": doc_version, "document": document})
}

#[sqlx::test]
async fn map_with_lights_area_and_lit_object_is_saved_and_opened_unchanged(
    pool: PgPool,
) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a().await?;
    let token = library.owners.token_a.clone();
    let document = document_with(6.0);

    let saved = library.save(&map, &token, body(1, &document)).await?;
    let opened = library.open_as(&map, &token).await?;

    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
    assert_eq!(opened.body["document"], document);
    Ok(())
}

// O corpo só leva o código; a mensagem do core com o valor é provada no `daidalos-api`.
#[sqlx::test]
async fn light_radius_41_is_400_and_saves_nothing(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a().await?;
    let token = library.owners.token_a.clone();
    let before = library.open_as(&map, &token).await?;

    let refused = library
        .save(&map, &token, body(1, &document_with(41.0)))
        .await?;
    let after = library.open_as(&map, &token).await?;

    assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{}", refused.body);
    assert_eq!(refused.body, json!({"code": "INVALID_BODY"}));
    assert_eq!(after.body, before.body);
    Ok(())
}

#[sqlx::test]
async fn lighting_document_with_an_old_version_is_409(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a().await?;
    let token = library.owners.token_a.clone();
    let document = document_with(6.0);
    library.save(&map, &token, body(1, &document)).await?;

    let stale = library
        .save(&map, &token, body(1, &document_with(2.0)))
        .await?;
    let opened = library.open_as(&map, &token).await?;

    assert_eq!(stale.status, StatusCode::CONFLICT, "{}", stale.body);
    assert_eq!(stale.body, json!({"code": "DOC_VERSION_CONFLICT"}));
    assert_eq!(opened.body["document"], document);
    Ok(())
}

#[sqlx::test]
async fn another_owner_neither_reads_nor_saves_a_lit_map(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a().await?;
    let document = document_with(6.0);
    library
        .save(&map, &library.owners.token_a, body(1, &document))
        .await?;

    let read = library.open_as(&map, &library.owners.token_b).await?;
    let saved = library
        .save(&map, &library.owners.token_b, body(2, &document_with(2.0)))
        .await?;
    let kept = library.open_as(&map, &library.owners.token_a).await?;

    assert_eq!(read.status, StatusCode::NOT_FOUND, "{}", read.body);
    assert_eq!(saved.status, StatusCode::NOT_FOUND, "{}", saved.body);
    assert_eq!(kept.body["document"], document);
    Ok(())
}
