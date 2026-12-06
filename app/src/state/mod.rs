//! Estado da aplicação fora dos componentes: a sessão, a biblioteca e o
//! autosave do mapa aberto (cada um com a máquina pura e o driver que a
//! executa contra os `services`).

mod library;
mod library_driver;
mod map_autosave;
mod map_save_driver;
mod session;
mod session_driver;

pub use library::{
    ActionOutcome, Crumb, CrumbLabel, FetchRequest, LibraryAction, LibraryContents, LibraryEffect,
    LibraryItem, LibraryListing, LibraryNotice, LibraryPlace, LibraryTransition, LibraryView,
    LoadState, MoveTarget, breadcrumb, can_drop, folder_path, move_targets, subfolders,
};
pub use library_driver::LibraryDriver;
pub use map_autosave::{
    AfterFailure, FailReason, MapAutosave, RetryPlan, SAVE_DELAY, SaveJob, SaveStatus, StopReason,
};
pub use map_save_driver::{MapSaveDriver, MapSavePorts, MapSaveTarget};
pub use session::{SessionEffect, SessionPhase, SessionTransition, SignedOutNotice, retry_delay};
pub use session_driver::SessionDriver;
