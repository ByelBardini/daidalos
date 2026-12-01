//! `GET /health`: sem autenticação, porque a saúde do serviço não é dado de usuário.

mod routes;
mod service;

use axum::Router;
use axum::routing::get;

use crate::app::AppState;

pub(crate) fn router() -> Router<AppState> {
    Router::new().route("/health", get(routes::get_health))
}
