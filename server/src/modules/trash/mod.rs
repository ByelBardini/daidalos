//! Lixeira da biblioteca: listar o que foi apagado direto (com o que a pasta
//! levou), restaurar (o órfão volta para a raiz), apagar de vez e esvaziar; e o
//! expurgo periódico do que passou de 30 dias.

mod domain;
mod error;
mod purge;
mod repository;
mod routes;
mod service;

use axum::Router;
use axum::routing::{delete, get, post};

pub use domain::{
    RestoreTarget, TRASH_RETENTION, TrashEntry, deletion_order, purge_at, restore_target,
};
pub use error::TrashError;
pub use purge::spawn_trash_purge;
pub use repository::{
    ExpiredTrashItem, PgTrashRepository, TrashRepository, TrashRepositoryError,
    TrashRepositoryFuture,
};
pub use service::{PurgeReport, TrashService};

use crate::app::AppState;

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/trash",
            get(routes::get_trash).delete(routes::delete_trash),
        )
        .route("/trash/{kind}/{id}", delete(routes::delete_item))
        .route("/trash/{kind}/{id}/restore", post(routes::post_restore))
}
