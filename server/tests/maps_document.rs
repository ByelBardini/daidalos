//! `PUT /maps/{id}/document` pelo `Router` real contra o Postgres: salvar com
//! `doc_version`, o 409 que não sobrescreve, o isolamento por dono, a lixeira,
//! o teto de 8 MiB, o documento inválido e a coluna `name` seguindo o documento.

mod support;

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use daidalos_api::maps::MAX_MAP_DOCUMENT_BYTES;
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
    let clock = Arc::new(FakeClock::new(datetime!(2026-12-03 10:00 UTC)));
    let owners = two_owners(pool, clock).await?;
    Ok(Library { owners })
}

impl Library {
    async fn call(
        &self,
        (method, uri): (Method, &str),
        token: Option<&str>,
        body: Option<Value>,
    ) -> Result<Reply, SupportError> {
        let request = json_request(method, uri, token, body.as_ref())?;
        send(&self.owners.router, request).await
    }

    async fn map_of_a(&self, name: &str) -> Result<String, SupportError> {
        create_map(&self.owners.router, &self.owners.token_a, name, None).await
    }

    async fn save(&self, map: &str, token: &str, body: Value) -> Result<Reply, SupportError> {
        let uri = format!("/maps/{map}/document");
        self.call((Method::PUT, &uri), Some(token), Some(body))
            .await
    }

    async fn open(&self, map: &str) -> Result<Value, SupportError> {
        let uri = format!("/maps/{map}");
        let reply = self
            .call((Method::GET, &uri), Some(&self.owners.token_a), None)
            .await?;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
        Ok(reply.body)
    }

    async fn send_raw(&self, map: &str, body: Vec<u8>) -> Result<Reply, SupportError> {
        let request = Request::builder()
            .method(Method::PUT)
            .uri(format!("/maps/{map}/document"))
            .header("authorization", format!("Bearer {}", self.owners.token_a))
            .header("content-type", "application/json")
            .body(Body::from(body))?;
        send(&self.owners.router, request).await
    }
}

fn save_body(doc_version: u64, document: &Value) -> Value {
    json!({"doc_version": doc_version, "document": document})
}

fn document(name: &str, shapes: &Value) -> Value {
    json!({
        "schema_version": 7,
        "name": name,
        "grid": {"color": "#000000", "opacity": 0.25, "thickness": 0.02, "style": "line", "visible": true},
        "background": "#d9cfb8",
        "lighting": {"enabled": false, "ambient": {"color": "#1b2440", "darkness": 0.7}},
        "layers": [floor_layer(shapes), walls_layer(&json!([]))]
    })
}

fn floor_layer(shapes: &Value) -> Value {
    json!({
        "id": "00000000-0000-7000-8000-000000000001",
        "name": "Chão",
        "visible": true,
        "locked": false,
        "opacity": 1.0,
        "content": {"kind": "floor", "shapes": shapes}
    })
}

fn walls_layer(walls: &Value) -> Value {
    json!({
        "id": "00000000-0000-7000-8000-000000000002",
        "name": "Paredes",
        "visible": true,
        "locked": false,
        "opacity": 1.0,
        "content": {"kind": "walls", "walls": walls}
    })
}

fn rectangle() -> Value {
    json!({
        "id": "00000000-0000-7000-8000-0000000000aa",
        "geometry": {"kind": "rect", "min": [1.0, 1.0], "max": [9.0, 7.0]},
        "fill": {"kind": "color", "color": "#8a8273"},
        "stroke": null
    })
}

fn crypt_with_rectangle() -> Value {
    document("Cripta", &json!([rectangle()]))
}

async fn stored_row(pool: &PgPool, map: &str) -> Result<(String, i64, String), SupportError> {
    let row = sqlx::query_as("SELECT name, doc_version, document::text FROM maps WHERE id = $1")
        .bind(Uuid::parse_str(map)?)
        .fetch_one(pool)
        .await?;
    Ok(row)
}

fn padded_request(map_version: u64, total_bytes: usize) -> Result<Vec<u8>, SupportError> {
    let body = json!({"doc_version": map_version, "document": document("Cripta", &json!([]))});
    let mut bytes = body.to_string().into_bytes();
    let padding = total_bytes
        .checked_sub(bytes.len())
        .ok_or("the request is already over the wanted size")?;
    // Espaço depois do JSON continua JSON válido: só o tamanho decide.
    bytes.extend(std::iter::repeat_n(b' ', padding));
    Ok(bytes)
}

#[sqlx::test]
async fn owner_saves_a_rectangle_and_opens_it_at_version_2(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a("Cripta").await?;

    let saved = library
        .save(
            &map,
            &library.owners.token_a,
            save_body(1, &crypt_with_rectangle()),
        )
        .await?;

    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
    assert_eq!(saved.body["doc_version"], 2);
    assert_eq!(saved.body["id"], map.as_str());
    let opened = library.open(&map).await?;
    assert_eq!(opened["document"], crypt_with_rectangle());
    assert_eq!(opened["summary"]["doc_version"], 2);
    Ok(())
}

#[sqlx::test]
async fn old_version_is_409_and_the_stored_document_stays(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a("Cripta").await?;
    let token = library.owners.token_a.clone();
    let first = library
        .save(&map, &token, save_body(1, &crypt_with_rectangle()))
        .await?;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    let before = stored_row(&pool, &map).await?;

    let stale = library
        .save(
            &map,
            &token,
            save_body(1, &document("Cripta velha", &json!([]))),
        )
        .await?;

    assert_eq!(stale.status, StatusCode::CONFLICT, "{}", stale.body);
    assert_eq!(stale.body, json!({"code": "DOC_VERSION_CONFLICT"}));
    assert_eq!(stored_row(&pool, &map).await?, before);
    Ok(())
}

#[sqlx::test]
async fn another_owner_saving_the_map_is_404_and_the_map_stays(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a("Cripta").await?;
    let before = stored_row(&pool, &map).await?;

    let refused = library
        .save(
            &map,
            &library.owners.token_b,
            save_body(1, &crypt_with_rectangle()),
        )
        .await?;

    assert_eq!(refused.status, StatusCode::NOT_FOUND, "{}", refused.body);
    assert_eq!(refused.body, json!({"code": "NOT_FOUND"}));
    assert_eq!(stored_row(&pool, &map).await?, before);
    Ok(())
}

#[sqlx::test]
async fn trashed_map_is_404(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a("Cripta").await?;
    let token = library.owners.token_a.clone();
    let trashed = library
        .call(
            (Method::DELETE, &format!("/maps/{map}")),
            Some(&token),
            None,
        )
        .await?;
    assert_eq!(trashed.status, StatusCode::NO_CONTENT, "{}", trashed.body);

    let refused = library
        .save(&map, &token, save_body(1, &crypt_with_rectangle()))
        .await?;

    assert_eq!(refused.status, StatusCode::NOT_FOUND, "{}", refused.body);
    assert_eq!(stored_row(&pool, &map).await?.1, 1);
    Ok(())
}

#[sqlx::test]
async fn body_one_byte_over_8_mib_is_413_and_exactly_8_mib_saves(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a("Cripta").await?;

    let over = library
        .send_raw(&map, padded_request(1, MAX_MAP_DOCUMENT_BYTES + 1)?)
        .await?;
    assert_eq!(over.status, StatusCode::PAYLOAD_TOO_LARGE, "{}", over.body);
    assert_eq!(over.body, json!({"code": "DOCUMENT_TOO_LARGE"}));
    assert_eq!(stored_row(&pool, &map).await?.1, 1);

    let at_limit = library
        .send_raw(&map, padded_request(1, MAX_MAP_DOCUMENT_BYTES)?)
        .await?;
    assert_eq!(at_limit.status, StatusCode::OK, "{}", at_limit.body);
    Ok(())
}

#[sqlx::test]
async fn polygon_with_two_points_is_400_invalid_body(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a("Cripta").await?;
    let segment = json!({
        "id": "00000000-0000-7000-8000-0000000000bb",
        "geometry": {"kind": "polygon", "points": [[1.0, 1.0], [5.0, 1.0]]},
        "fill": {"kind": "color", "color": "#8a8273"},
        "stroke": null
    });

    let refused = library
        .save(
            &map,
            &library.owners.token_a,
            save_body(1, &document("Cripta", &json!([segment]))),
        )
        .await?;

    assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{}", refused.body);
    assert_eq!(refused.body, json!({"code": "INVALID_BODY"}));
    assert_eq!(stored_row(&pool, &map).await?.1, 1);
    Ok(())
}

#[sqlx::test]
async fn without_a_token_is_401(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a("Cripta").await?;
    let body = json!({"doc_version": 1, "document": crypt_with_rectangle()});

    let refused = library
        .call(
            (Method::PUT, &format!("/maps/{map}/document")),
            None,
            Some(body),
        )
        .await?;

    assert_eq!(refused.status, StatusCode::UNAUTHORIZED, "{}", refused.body);
    assert_eq!(stored_row(&pool, &map).await?.1, 1);
    Ok(())
}

#[sqlx::test]
async fn the_name_column_follows_the_document_name(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a("Cripta").await?;
    let token = library.owners.token_a.clone();

    let saved = library
        .save(
            &map,
            &token,
            save_body(1, &document("Cripta — térreo", &json!([]))),
        )
        .await?;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
    assert_eq!(saved.body["name"], "Cripta — térreo");

    let listed = library
        .call((Method::GET, "/maps?folder=root"), Some(&token), None)
        .await?;
    assert_eq!(listed.status, StatusCode::OK, "{}", listed.body);
    assert_eq!(listed.body["maps"][0]["name"], "Cripta — térreo");
    assert_eq!(stored_row(&pool, &map).await?.0, "Cripta — térreo");
    Ok(())
}

fn texture(source: &Value) -> Value {
    json!({"kind": "texture", "texture": source, "scale": 2.0, "fallback": "#8a8273"})
}

fn textured_rectangle(scale: f64, hash: &str) -> Value {
    let stroke_paint = texture(&json!({"kind": "upload", "hash": hash}));
    let mut paint = texture(&json!({"kind": "builtin", "id": "pedra-lisa"}));
    paint["scale"] = json!(scale);
    json!({
        "id": "00000000-0000-7000-8000-0000000000aa",
        "geometry": {"kind": "rect", "min": [1.0, 1.0], "max": [9.0, 7.0]},
        "fill": paint,
        "stroke": {"paint": stroke_paint, "width": 0.1}
    })
}

fn textured_crypt() -> Value {
    document(
        "Cripta",
        &json!([textured_rectangle(2.0, &"ab".repeat(32))]),
    )
}

#[sqlx::test]
async fn textured_document_is_saved_and_opened_unchanged(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a("Cripta").await?;

    let saved = library
        .save(
            &map,
            &library.owners.token_a,
            save_body(1, &textured_crypt()),
        )
        .await?;

    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
    assert_eq!(library.open(&map).await?["document"], textured_crypt());
    Ok(())
}

#[sqlx::test]
async fn schema_3_document_from_an_old_app_is_accepted_and_returns_as_schema_7(
    pool: PgPool,
) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a("Cripta").await?;
    let old_shape = json!({
        "id": "00000000-0000-7000-8000-0000000000aa",
        "geometry": {"kind": "rect", "min": [1.0, 1.0], "max": [9.0, 7.0]},
        "fill": "#8a8273",
        "stroke": {"color": "#5b564d", "width": 0.1}
    });
    let mut old = document("Cripta", &json!([old_shape]));
    old["schema_version"] = json!(3);
    old["layers"] = json!([floor_layer(&json!([old_shape]))]);

    let saved = library
        .save(&map, &library.owners.token_a, save_body(1, &old))
        .await?;

    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
    let opened = library.open(&map).await?;
    assert_eq!(opened["document"]["schema_version"], 7);
    let shape = &opened["document"]["layers"][0]["content"]["shapes"][0];
    assert_eq!(shape["fill"], json!({"kind": "color", "color": "#8a8273"}));
    assert_eq!(
        shape["stroke"],
        json!({"paint": {"kind": "color", "color": "#5b564d"}, "width": 0.1})
    );
    Ok(())
}

#[sqlx::test]
async fn texture_scale_99_is_400_invalid_body_and_saves_nothing(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a("Cripta").await?;
    let wide = document(
        "Cripta",
        &json!([textured_rectangle(99.0, &"ab".repeat(32))]),
    );

    let refused = library
        .save(&map, &library.owners.token_a, save_body(1, &wide))
        .await?;

    assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{}", refused.body);
    assert_eq!(refused.body, json!({"code": "INVALID_BODY"}));
    assert_eq!(stored_row(&pool, &map).await?.1, 1);
    Ok(())
}

#[sqlx::test]
async fn upload_hash_with_ten_digits_is_400_invalid_body(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a("Cripta").await?;
    let short = document("Cripta", &json!([textured_rectangle(2.0, "0123456789")]));

    let refused = library
        .save(&map, &library.owners.token_a, save_body(1, &short))
        .await?;

    assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{}", refused.body);
    assert_eq!(refused.body, json!({"code": "INVALID_BODY"}));
    assert_eq!(stored_row(&pool, &map).await?.1, 1);
    Ok(())
}

#[sqlx::test]
async fn another_owner_saving_a_textured_document_is_404_and_reads_nothing(
    pool: PgPool,
) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a("Cripta").await?;
    let token_a = library.owners.token_a.clone();
    let saved = library
        .save(&map, &token_a, save_body(1, &textured_crypt()))
        .await?;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
    let before = stored_row(&pool, &map).await?;

    let refused = library
        .save(
            &map,
            &library.owners.token_b,
            save_body(2, &textured_crypt()),
        )
        .await?;
    let read = library
        .call(
            (Method::GET, &format!("/maps/{map}")),
            Some(&library.owners.token_b),
            None,
        )
        .await?;

    assert_eq!(refused.status, StatusCode::NOT_FOUND, "{}", refused.body);
    assert_eq!(read.status, StatusCode::NOT_FOUND, "{}", read.body);
    assert_eq!(stored_row(&pool, &map).await?, before);
    Ok(())
}

#[sqlx::test]
async fn textured_document_with_an_old_version_is_409(pool: PgPool) -> TestResult {
    let library = library(&pool).await?;
    let map = library.map_of_a("Cripta").await?;
    let token = library.owners.token_a.clone();
    library
        .save(&map, &token, save_body(1, &textured_crypt()))
        .await?;

    let stale = library
        .save(&map, &token, save_body(1, &textured_crypt()))
        .await?;

    assert_eq!(stale.status, StatusCode::CONFLICT, "{}", stale.body);
    assert_eq!(stale.body, json!({"code": "DOC_VERSION_CONFLICT"}));
    Ok(())
}
