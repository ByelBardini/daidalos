//! Tags da biblioteca: listar com a contagem de mapas vivos, criar e renomear
//! (únicas por dono sem diferenciar maiúscula: colisão é 409), apagar (sai dos
//! mapas, mapa nenhum é apagado) e definir as tags de um mapa.

mod domain;
mod error;
mod repository;
mod routes;
mod service;

use axum::Router;
use axum::routing::{get, patch, put};

pub use domain::{
    MapTagsChange, MapTagsWrite, Tag, TagEntry, TagWrite, UNIQUE_NAME_INDEX, is_name_collision,
    tag_uuid, written_entry,
};
pub use error::TagsError;
pub use repository::{PgTagRepository, TagRepository, TagRepositoryError, TagRepositoryFuture};
pub use service::TagsService;

use crate::app::AppState;

// O `PUT /maps/{id}/tags` mora aqui para o módulo `maps` não depender das tags.
pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/tags", get(routes::get_tags).post(routes::post_tag))
        .route(
            "/tags/{id}",
            patch(routes::patch_tag).delete(routes::delete_tag),
        )
        .route("/maps/{id}/tags", put(routes::put_map_tags))
}
