//! `GET /health` pelo `Router` real: o status diz se o banco responde, sem autenticação.

use axum::Router;
use axum::body::{Body, Bytes};
use axum::http::{Method, Request, StatusCode};
use daidalos_server::app::{AppPorts, AppState, build_router};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use std::time::Duration;

use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn router_over(pool: PgPool) -> Result<Router, Box<dyn std::error::Error>> {
    Ok(build_router(AppState::new(pool, AppPorts::production())?))
}

async fn send(
    router: Router,
    method: Method,
    uri: &str,
) -> Result<(StatusCode, Bytes), Box<dyn std::error::Error>> {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::empty())?;
    let response = router.oneshot(request).await?;
    let status = response.status();
    let body = response.into_body().collect().await?.to_bytes();
    Ok((status, body))
}

#[sqlx::test(migrations = "./migrations")]
async fn health_with_database_answering_is_200_ok(pool: PgPool) -> TestResult {
    let (status, body) = send(router_over(pool)?, Method::GET, "/health").await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        serde_json::from_slice::<Value>(&body)?,
        json!({"status": "ok", "database": "ok"})
    );
    Ok(())
}

fn assert_degraded(status: StatusCode, body: &[u8]) -> TestResult {
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        serde_json::from_slice::<Value>(body)?,
        json!({"status": "degraded", "database": "unavailable"})
    );
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn health_with_closed_pool_is_503_degraded(pool: PgPool) -> TestResult {
    let router = router_over(pool.clone())?;
    pool.close().await;
    let (status, body) = send(router, Method::GET, "/health").await?;
    assert_degraded(status, &body)
}

// Um host `.invalid` nunca resolve: cobre a conexão que falha (ou o prazo do ping)
// sem depender de nenhum Postgres de quem roda o teste.
#[tokio::test]
async fn health_with_unreachable_database_is_503_degraded() -> TestResult {
    let pool = PgPoolOptions::new()
        .acquire_timeout(Duration::from_millis(500))
        .connect_lazy("postgres://daidalos:daidalos@daidalos-db.invalid:5432/daidalos")?;
    let (status, body) = send(router_over(pool)?, Method::GET, "/health").await?;
    assert_degraded(status, &body)
}

#[sqlx::test(migrations = "./migrations")]
async fn unknown_route_is_404(pool: PgPool) -> TestResult {
    let (status, _) = send(router_over(pool)?, Method::GET, "/rota-que-nao-existe").await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn post_health_is_405(pool: PgPool) -> TestResult {
    let (status, _) = send(router_over(pool)?, Method::POST, "/health").await?;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    Ok(())
}
