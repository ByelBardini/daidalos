//! Borda HTTP da lixeira: `GET`/`DELETE /trash`, `POST /trash/{kind}/{id}/restore`
//! e `DELETE /trash/{kind}/{id}`. O dono vem sempre do `AuthUser`.

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use daidalos_api::trash::{RestoreResponse, TrashKind, TrashListResponse};

use super::error::TrashError;
use crate::app::AppState;
use crate::auth::AuthUser;

const ITEM_SHAPE: &str = "path /trash/{kind}/{id} with kind map|folder";

type ItemPath = Result<Path<(TrashKind, String)>, PathRejection>;

pub(super) async fn get_trash(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<TrashListResponse>, TrashError> {
    Ok(Json(state.trash.list(auth.user_id).await?))
}

pub(super) async fn post_restore(
    State(state): State<AppState>,
    auth: AuthUser,
    path: ItemPath,
) -> Result<Json<RestoreResponse>, TrashError> {
    let (kind, id) = item_of(path)?;
    Ok(Json(state.trash.restore(auth.user_id, kind, &id).await?))
}

pub(super) async fn delete_item(
    State(state): State<AppState>,
    auth: AuthUser,
    path: ItemPath,
) -> Result<StatusCode, TrashError> {
    let (kind, id) = item_of(path)?;
    state.trash.purge(auth.user_id, kind, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn delete_trash(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<StatusCode, TrashError> {
    state.trash.empty(auth.user_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

fn item_of(path: ItemPath) -> Result<(TrashKind, String), TrashError> {
    let Path(item) = path.map_err(|rejection| TrashError::InvalidPath {
        expected: ITEM_SHAPE,
        reason: rejection.body_text(),
    })?;
    Ok(item)
}
