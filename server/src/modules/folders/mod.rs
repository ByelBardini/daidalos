//! Pastas da biblioteca: aninhadas até 16 níveis, nomes livres, e apagar leva a
//! subárvore e os mapas dela para a lixeira com o mesmo `trash_root_id`.

mod domain;
mod error;
mod repository;
mod routes;
mod service;

use axum::Router;
use axum::routing::{get, patch};

pub use domain::{Folder, FolderEntry, LiveFolders};
pub use error::FoldersError;
pub use repository::{
    FolderRepository, FolderRepositoryError, FolderRepositoryFuture, PgFolderRepository,
};
pub use service::FoldersService;

use crate::app::AppState;

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/folders",
            get(routes::get_folders).post(routes::post_folder),
        )
        .route(
            "/folders/{id}",
            patch(routes::patch_folder).delete(routes::delete_folder),
        )
}
