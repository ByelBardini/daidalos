//! Borda HTTP das pastas: `GET /folders`, `POST /folders`, `PATCH /folders/{id}`
//! e `DELETE /folders/{id}`. O dono vem sempre do `AuthUser`.

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use daidalos_api::folders::{
    CreateFolderRequest, FolderListResponse, FolderSummary, UpdateFolderRequest,
};
use daidalos_api::library::FolderId;

use super::error::FoldersError;
use crate::app::AppState;
use crate::auth::AuthUser;

const CREATE_SHAPE: &str =
    "JSON {\"name\": 1..=80 chars, \"parent_id\": folder id or null}, no other field";
const UPDATE_SHAPE: &str =
    "JSON with \"name\" (1..=80 chars) and/or \"parent_id\" (folder id or null), no other field";

pub(super) async fn get_folders(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<FolderListResponse>, FoldersError> {
    Ok(Json(state.folders.list(auth.user_id).await?))
}

pub(super) async fn post_folder(
    State(state): State<AppState>,
    auth: AuthUser,
    body: Result<Json<CreateFolderRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<FolderSummary>), FoldersError> {
    let Json(request) = body.map_err(|rejection| invalid_body(CREATE_SHAPE, &rejection))?;
    let created = state.folders.create(auth.user_id, &request).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

pub(super) async fn patch_folder(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    body: Result<Json<UpdateFolderRequest>, JsonRejection>,
) -> Result<Json<FolderSummary>, FoldersError> {
    let Json(request) = body.map_err(|rejection| invalid_body(UPDATE_SHAPE, &rejection))?;
    let id = FolderId::new(id);
    Ok(Json(
        state.folders.update(auth.user_id, &id, &request).await?,
    ))
}

pub(super) async fn delete_folder(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> Result<StatusCode, FoldersError> {
    state
        .folders
        .trash(auth.user_id, &FolderId::new(id))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

fn invalid_body(expected: &'static str, rejection: &JsonRejection) -> FoldersError {
    FoldersError::InvalidBody {
        expected,
        reason: rejection.body_text(),
    }
}
