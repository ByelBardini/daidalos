//! Borda HTTP das tags: `GET`/`POST /tags`, `PATCH`/`DELETE /tags/{id}` e
//! `PUT /maps/{id}/tags`. O dono vem sempre do `AuthUser`.

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use daidalos_api::library::{MapId, TagId};
use daidalos_api::maps::{MapSummary, SetMapTagsRequest};
use daidalos_api::tags::{CreateTagRequest, RenameTagRequest, TagListResponse, TagSummary};

use super::error::TagsError;
use crate::app::AppState;
use crate::auth::AuthUser;

const NAME_SHAPE: &str = "JSON {\"name\": 1..=40 chars, no spaces at the ends}, no other field";
const SET_SHAPE: &str = "JSON {\"tag_ids\": up to 20 distinct tag ids}, no other field";

pub(super) async fn get_tags(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<TagListResponse>, TagsError> {
    Ok(Json(state.tags.list(auth.user_id).await?))
}

pub(super) async fn post_tag(
    State(state): State<AppState>,
    auth: AuthUser,
    body: Result<Json<CreateTagRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<TagSummary>), TagsError> {
    let Json(request) = body.map_err(|rejection| invalid(NAME_SHAPE, &rejection))?;
    let created = state.tags.create(auth.user_id, &request).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

pub(super) async fn patch_tag(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    body: Result<Json<RenameTagRequest>, JsonRejection>,
) -> Result<Json<TagSummary>, TagsError> {
    let Json(request) = body.map_err(|rejection| invalid(NAME_SHAPE, &rejection))?;
    let id = TagId::new(id);
    Ok(Json(state.tags.rename(auth.user_id, &id, &request).await?))
}

pub(super) async fn delete_tag(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> Result<StatusCode, TagsError> {
    state.tags.delete(auth.user_id, &TagId::new(id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn put_map_tags(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    body: Result<Json<SetMapTagsRequest>, JsonRejection>,
) -> Result<Json<MapSummary>, TagsError> {
    let Json(request) = body.map_err(|rejection| invalid(SET_SHAPE, &rejection))?;
    let id = MapId::new(id);
    let summary = state.tags.set_map_tags(auth.user_id, &id, &request).await?;
    Ok(Json(summary))
}

fn invalid(expected: &'static str, rejection: &JsonRejection) -> TagsError {
    TagsError::InvalidBody {
        expected,
        reason: rejection.body_text(),
    }
}
