//! Estado da aplicação fora dos componentes: a biblioteca, a atualização do
//! app e o autosave do mapa aberto (cada um com a máquina pura e o driver que
//! a executa contra os `services`).

mod library;
mod library_driver;
mod map_autosave;
mod map_save_driver;
mod update;
mod update_driver;

pub use library::{
    ActionOutcome, Crumb, CrumbLabel, FetchRequest, LibraryAction, LibraryContents, LibraryEffect,
    LibraryItem, LibraryListing, LibraryNotice, LibraryPlace, LibraryTransition, LibraryView,
    LoadState, MoveTarget, breadcrumb, can_drop, folder_path, move_targets, subfolders,
};
pub use library_driver::LibraryDriver;
pub use map_autosave::{MapAutosave, RetryPlan, SAVE_DELAY, SaveJob, SaveStatus, StopReason};
pub use map_save_driver::{MapSaveDriver, MapSaveTarget};
pub use update::AppUpdate;
pub use update_driver::UpdateDriver;
