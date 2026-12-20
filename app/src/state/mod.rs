//! Estado da aplicação fora dos componentes: a biblioteca, a atualização do
//! app, o autosave do mapa aberto, a exportação em imagem, as miniaturas e o minimapa (cada
//! um com o estado puro e o driver que o executa contra os `services`).

mod export_driver;
mod export_job;
mod kit_driver;
mod kit_import;
mod library;
mod library_driver;
mod library_watch;
mod map_autosave;
mod map_save_driver;
mod minimap_render;
mod thumbnail_driver;
mod thumbnails;
mod update;
mod update_driver;

pub use export_driver::{ExportDriver, ExportPorts};
pub use export_job::{ExportExecutor, ExportFailure, ExportRequest, ExportStatus, ThreadExecutor};
pub use kit_driver::{
    EmptyKitFolderOpener, KitDriver, KitFolderOpener, KitPorts, LocalKitFolderOpener,
    use_kit_contexts,
};
pub use kit_import::{KitCatalog, KitFailure, KitImportStatus, KitRevision};
pub use library::{
    ActionOutcome, Crumb, CrumbLabel, FetchRequest, LibraryAction, LibraryContents, LibraryEffect,
    LibraryItem, LibraryListing, LibraryNotice, LibraryPlace, LibraryTransition, LibraryView,
    LoadState, MoveTarget, breadcrumb, can_drop, folder_path, move_targets, subfolders,
};
pub use library_driver::LibraryDriver;
pub(crate) use library_watch::{ExternalChanges, LibraryWatch};
pub use map_autosave::{MapAutosave, RetryPlan, SAVE_DELAY, SaveJob, SaveStatus, StopReason};
pub use map_save_driver::{MapSaveDriver, MapSaveTarget};
pub use minimap_render::{MinimapImage, MinimapPorts, MinimapRender};
pub use thumbnail_driver::{ThumbnailDriver, ThumbnailPorts};
pub use thumbnails::Thumbnails;
pub use update::AppUpdate;
pub use update_driver::UpdateDriver;
