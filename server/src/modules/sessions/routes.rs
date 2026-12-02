//! Borda HTTP do auth: `POST /auth/login`, `POST /auth/logout` e `GET /me`.

use std::net::SocketAddr;

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode};
use daidalos_api::auth::{LoginRequest, LoginResponse, MeResponse};

use super::error::SessionsError;
use crate::app::AppState;
use crate::auth::{AuthUser, bearer_token};

/// A tentativa conta no limitador antes de a senha ser conferida, certa ou errada.
pub(super) async fn post_login(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    body: Result<Json<LoginRequest>, JsonRejection>,
) -> Result<Json<LoginResponse>, SessionsError> {
    let Json(request) = body.map_err(|rejection| SessionsError::InvalidBody {
        reason: rejection.body_text(),
    })?;
    let now = state.sessions.now();
    state
        .login_limiter
        .check_and_record(peer.ip(), request.username(), now)?;
    Ok(Json(state.sessions.login(&request).await?))
}

/// Sem cabeçalho ou com token malformado não há o que apagar: 204 do mesmo jeito.
pub(super) async fn post_logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<StatusCode, SessionsError> {
    if let Ok(token) = bearer_token(&headers) {
        state.sessions.logout(&token).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn get_me(auth: AuthUser) -> Json<MeResponse> {
    Json(MeResponse { user: auth.user })
}
