//! Sessões: o prazo (30 dias com "Manter conectado", 12 h sem), o vencimento, a renovação
//! deslizante, o repositório e as rotas do login, do logout e do `/me`.

mod domain;
mod error;
mod repository;
mod routes;
mod service;

use axum::Router;
use axum::routing::{get, post};

pub use domain::{Session, SessionTerm};
pub use error::{SessionsError, UnauthenticatedReason};
pub use repository::{
    PgSessionRepository, SessionRepository, SessionRepositoryError, SessionRepositoryFuture,
};
pub use service::{SessionsPorts, SessionsService, session_user};

use crate::app::AppState;

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/auth/login", post(routes::post_login))
        .route("/auth/logout", post(routes::post_logout))
        .route("/me", get(routes::get_me))
}
