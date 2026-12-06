//! Mapas da biblioteca: listar por pasta, tag ou busca, criar, abrir, renomear
//! e salvar o documento com `doc_version` (versão velha é 409), mover, duplicar
//! e mandar para a lixeira.

mod domain;
mod error;
mod repository;
mod routes;
mod service;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{get, post, put};
use daidalos_api::maps::MAX_MAP_DOCUMENT_BYTES;

pub use domain::{
    ListFilter, MapTag, SaveDocumentOutcome, StoredMap, like_pattern, rename_outcome,
    save_document_outcome, unix_millis,
};
pub use error::MapsError;
pub use repository::{MapRepository, MapRepositoryError, MapRepositoryFuture, PgMapRepository};
pub use service::MapsService;

use crate::app::AppState;

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/maps", get(routes::get_maps).post(routes::post_map))
        .route(
            "/maps/{id}",
            get(routes::get_map)
                .patch(routes::patch_map)
                .delete(routes::delete_map),
        )
        .route("/maps/{id}/folder", put(routes::put_map_folder))
        .route(
            "/maps/{id}/document",
            put(routes::put_map_document).layer(DefaultBodyLimit::max(MAX_MAP_DOCUMENT_BYTES)),
        )
        .route("/maps/{id}/duplicate", post(routes::post_map_duplicate))
}
