//! Mapas da biblioteca: listar por pasta, tag ou busca, criar, abrir, renomear
//! com `doc_version` (versão velha é 409), mover, duplicar e mandar para a lixeira.

mod domain;
mod error;
mod repository;
mod routes;
mod service;

use axum::Router;
use axum::routing::{get, post, put};

pub use domain::{
    ListFilter, MapTag, RenameOutcome, StoredMap, like_pattern, rename_outcome, unix_millis,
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
        .route("/maps/{id}/duplicate", post(routes::post_map_duplicate))
}
