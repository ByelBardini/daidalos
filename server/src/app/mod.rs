//! Monta o `Router` da API: o estado compartilhado, os módulos e o log de cada requisição.

use std::time::Instant;

use axum::Router;
use axum::extract::Request;
use axum::middleware::{self, Next};
use axum::response::Response;
use sqlx::PgPool;

use crate::modules;

/// O que todo handler recebe por `State`.
///
/// # Examples
///
/// ```no_run
/// # async fn boot(pool: sqlx::PgPool) {
/// use daidalos_server::app::{AppState, build_router};
///
/// let router = build_router(AppState { pool });
/// # }
/// ```
#[derive(Debug, Clone)]
pub struct AppState {
    /// Pool do Postgres aberto no boot.
    pub pool: PgPool,
}

/// O `Router` completo: um `router()` por módulo de `crate::modules`, com o log por requisição.
///
/// # Examples
///
/// ```no_run
/// # async fn serve(pool: sqlx::PgPool) -> std::io::Result<()> {
/// use daidalos_server::app::{AppState, build_router};
///
/// let listener = tokio::net::TcpListener::bind("127.0.0.1:8080").await?;
/// axum::serve(listener, build_router(AppState { pool })).await
/// # }
/// ```
pub fn build_router(state: AppState) -> Router {
    Router::new()
        .merge(modules::health::router())
        .layer(middleware::from_fn(log_request))
        .with_state(state)
}

async fn log_request(request: Request, next: Next) -> Response {
    let method = request.method().clone();
    let path = request.uri().path().to_owned();
    let started = Instant::now();
    let response = next.run(request).await;
    tracing::info!(
        %method,
        %path,
        status = response.status().as_u16(),
        latency = ?started.elapsed(),
        "request"
    );
    response
}
