//! Borda HTTP dos mapas: `GET`/`POST /maps`, `GET`/`PATCH`/`DELETE /maps/{id}`,
//! `PUT /maps/{id}/folder`, `PUT /maps/{id}/document` e `POST /maps/{id}/duplicate`.
//! O dono vem sempre do `AuthUser`.

use axum::Json;
use axum::extract::rejection::{JsonRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use daidalos_api::library::MapId;
use daidalos_api::maps::{
    CreateMapRequest, MAX_MAP_DOCUMENT_BYTES, MapListQuery, MapListResponse, MapResponse,
    MapSummary, MoveMapRequest, RenameMapRequest, SaveMapDocumentRequest,
};

use super::error::MapsError;
use crate::app::AppState;
use crate::auth::AuthUser;

const LIST_SHAPE: &str = "query with one of folder=<id|root>, tag=<id> or q=<1..=120 chars>, \
     and optional sort=edited|name|created";
const CREATE_SHAPE: &str =
    "JSON {\"name\": 1..=120 chars, \"folder_id\": folder id or null}, no other field";
const RENAME_SHAPE: &str = "JSON {\"doc_version\": u64, \"name\": 1..=120 chars}, no other field";
const MOVE_SHAPE: &str = "JSON {\"folder_id\": folder id or null}, no other field";
const DOCUMENT_SHAPE: &str =
    "JSON {\"doc_version\": u64, \"document\": map document}, no other field";

pub(super) async fn get_maps(
    State(state): State<AppState>,
    auth: AuthUser,
    pairs: Result<Query<Vec<(String, String)>>, QueryRejection>,
) -> Result<Json<MapListResponse>, MapsError> {
    let Query(pairs) = pairs.map_err(|rejection| invalid(LIST_SHAPE, rejection.body_text()))?;
    let query = MapListQuery::from_query_pairs(&pairs)
        .map_err(|error| invalid(LIST_SHAPE, error.to_string()))?;
    Ok(Json(state.maps.list(auth.user_id, &query).await?))
}

pub(super) async fn post_map(
    State(state): State<AppState>,
    auth: AuthUser,
    body: Result<Json<CreateMapRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<MapSummary>), MapsError> {
    let Json(request) = body.map_err(|rejection| invalid(CREATE_SHAPE, rejection.body_text()))?;
    let created = state.maps.create(auth.user_id, &request).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

pub(super) async fn get_map(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<MapResponse>, MapsError> {
    Ok(Json(state.maps.open(auth.user_id, &MapId::new(id)).await?))
}

pub(super) async fn patch_map(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    body: Result<Json<RenameMapRequest>, JsonRejection>,
) -> Result<Json<MapSummary>, MapsError> {
    let Json(request) = body.map_err(|rejection| invalid(RENAME_SHAPE, rejection.body_text()))?;
    let id = MapId::new(id);
    Ok(Json(state.maps.rename(auth.user_id, &id, &request).await?))
}

pub(super) async fn put_map_folder(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    body: Result<Json<MoveMapRequest>, JsonRejection>,
) -> Result<Json<MapSummary>, MapsError> {
    let Json(request) = body.map_err(|rejection| invalid(MOVE_SHAPE, rejection.body_text()))?;
    let id = MapId::new(id);
    Ok(Json(state.maps.move_to(auth.user_id, &id, &request).await?))
}

pub(super) async fn put_map_document(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    body: Result<Json<SaveMapDocumentRequest>, JsonRejection>,
) -> Result<Json<MapSummary>, MapsError> {
    let Json(request) = body.map_err(|rejection| document_rejection(&rejection))?;
    let id = MapId::new(id);
    let saved = state.maps.save_document(auth.user_id, &id, request).await?;
    Ok(Json(saved))
}

// O `DefaultBodyLimit` da rota recusa pelo extrator: 413 é o corpo grande demais.
fn document_rejection(rejection: &JsonRejection) -> MapsError {
    if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
        return MapsError::DocumentTooLarge {
            limit: MAX_MAP_DOCUMENT_BYTES,
        };
    }
    invalid(DOCUMENT_SHAPE, rejection.body_text())
}

pub(super) async fn post_map_duplicate(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> Result<(StatusCode, Json<MapSummary>), MapsError> {
    let copy = state.maps.duplicate(auth.user_id, &MapId::new(id)).await?;
    Ok((StatusCode::CREATED, Json(copy)))
}

pub(super) async fn delete_map(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> Result<StatusCode, MapsError> {
    state.maps.trash(auth.user_id, &MapId::new(id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

fn invalid(expected: &'static str, reason: String) -> MapsError {
    MapsError::InvalidBody { expected, reason }
}
