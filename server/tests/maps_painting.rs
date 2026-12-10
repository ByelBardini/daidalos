//! `PUT /maps/{id}/document` com o chão pintado (schema 8): traço, célula e
//! recorte da borracha, a recusa do core e o documento antigo migrado.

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
    let clock = Arc::new(FakeClock::new(datetime!(2026-12-09 10:00 UTC)));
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
        body: Option<Value>,
    ) -> Result<Reply, SupportError> {
        let token = Some(self.owners.token_a.as_str());
        let request = json_request(method, uri, token, body.as_ref())?;
        send(&self.owners.router, request).await
    }

    async fn save(&self, map: &str, document: &Value) -> Result<Reply, SupportError> {
        let uri = format!("/maps/{map}/document");
        let body = json!({"doc_version": 1, "document": document});
        self.call((Method::PUT, &uri), Some(body)).await
    }

    async fn open(&self, map: &str) -> Result<Value, SupportError> {
        let reply = self
            .call((Method::GET, &format!("/maps/{map}")), None)
            .await?;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
        Ok(reply.body)
    }
}

fn item(id: u8, geometry: &Value) -> Value {
    json!({
        "id": format!("00000000-0000-7000-8000-0000000000f{id}"),
        "geometry": geometry,
        "fill": {"kind": "color", "color": "#8a8273"},
        "stroke": null
    })
}

fn stroke(width: f64) -> Value {
    item(
        1,
        &json!({"kind": "brush", "points": [[1.0, 1.0], [3.0, 2.0]], "width": width, "softness": 0.5}),
    )
}

fn painted_floor() -> Value {
    let cells = item(2, &json!({"kind": "cells", "cells": [[0, 0], [1, 0]]}));
    let mut erased = item(
        3,
        &json!({"kind": "rect", "min": [1.0, 1.0], "max": [9.0, 7.0]}),
    );
    erased["erasures"] =
        json!([{"points": [[2.0, 2.0], [4.0, 2.0]], "width": 1.5, "softness": 0.0}]);
    json!([stroke(2.0), cells, erased])
}

fn document_with(shapes: &Value) -> Value {
    json!({
        "schema_version": 8,
        "name": "Cripta",
        "grid": {"color": "#000000", "opacity": 0.25, "thickness": 0.02, "style": "line", "visible": true},
        "background": "#d9cfb8",
        "lighting": {"enabled": false, "ambient": {"color": "#1b2440", "darkness": 0.7}},
        "layers": [{
            "id": "00000000-0000-7000-8000-000000000001",
            "name": "Chão", "visible": true, "locked": false, "opacity": 1.0,
            "content": {"kind": "floor", "shapes": shapes}
        }]
    })
}

async fn store_as(pool: &PgPool, map: &str, version: i32, document: &Value) -> TestResult {
    sqlx::query("UPDATE maps SET document = $2::jsonb, schema_version = $3 WHERE id = $1")
        .bind(Uuid::parse_str(map)?)
        .bind(document.to_string())
        .bind(version)
        .execute(pool)
        .await?;
    Ok(())
}

async fn schema_column(pool: &PgPool, map: &str) -> Result<i32, SupportError> {
    let version = sqlx::query_scalar("SELECT schema_version FROM maps WHERE id = $1")
        .bind(Uuid::parse_str(map)?)
        .fetch_one(pool)
        .await?;
    Ok(version)
}

#[sqlx::test]
async fn brush_stroke_cells_and_erasure_are_saved_and_opened_unchanged(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a().await?;
    let document = document_with(&painted_floor());

    let saved = library.save(&map, &document).await?;
    let opened = library.open(&map).await?;

    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
    assert_eq!(opened["document"], document);
    assert_eq!(schema_column(&pool, &map).await?, 8);
    Ok(())
}

#[sqlx::test]
async fn brush_width_20_is_400_invalid_body_and_saves_nothing(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a().await?;
    let before = library.open(&map).await?;

    let refused = library
        .save(&map, &document_with(&json!([stroke(20.0)])))
        .await?;
    let after = library.open(&map).await?;

    assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{}", refused.body);
    assert_eq!(refused.body, json!({"code": "INVALID_BODY"}));
    assert_eq!(after, before);
    Ok(())
}

#[sqlx::test]
async fn schema_7_document_in_the_database_opens_as_schema_8(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a().await?;
    let rectangle = item(
        4,
        &json!({"kind": "rect", "min": [1.0, 1.0], "max": [9.0, 7.0]}),
    );
    let mut old = document_with(&json!([rectangle]));
    old["schema_version"] = json!(7);
    store_as(&pool, &map, 7, &old).await?;

    let opened = library.open(&map).await?;

    old["schema_version"] = json!(8);
    assert_eq!(opened["document"], old);
    Ok(())
}

#[sqlx::test]
async fn schema_1_document_is_migrated_and_written_back_as_schema_8(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a().await?;
    let mut old = document_with(&json!([]));
    old["schema_version"] = json!(1);
    if let Some(fields) = old.as_object_mut() {
        fields.remove("lighting");
        fields.remove("layers");
    }
    store_as(&pool, &map, 1, &old).await?;
    let opened = library.open(&map).await?;

    let renamed = library
        .call(
            (Method::PATCH, &format!("/maps/{map}")),
            Some(json!({"doc_version": 1, "name": "Cripta"})),
        )
        .await?;

    assert_eq!(opened["document"]["schema_version"], 8);
    assert_eq!(renamed.status, StatusCode::OK, "{}", renamed.body);
    assert_eq!(schema_column(&pool, &map).await?, 8);
    Ok(())
}
