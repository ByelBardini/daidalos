//! O estado dos kits ([`KitImportStatus`], [`KitCatalog`]) e o trabalho que
//! importa uma pasta fora da thread da interface, avisando por um canal.

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::mpsc::UnboundedSender;

use crate::services::{
    Kit, KitFolder, KitImportError, KitImportPorts, KitProgress, KitStore, KitStoreError,
    KitSummary, ObjectStore, TextureStore, import_kit,
};

/// Por que uma importação não gravou o kit.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::KitImportError;
/// use daidalos_app::state::KitFailure;
///
/// let empty = KitImportError::NoImages { folder: "Notas".to_owned() };
/// assert_ne!(KitFailure::Import(empty), KitFailure::Interrupted);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum KitFailure {
    /// O importador recusou a pasta ou não conseguiu gravar.
    Import(KitImportError),
    /// O trabalho morreu no meio (pânico, thread que não abriu).
    Interrupted,
}

/// O que as telas mostram da importação de um kit.
///
/// # Examples
///
/// ```
/// use daidalos_app::state::KitImportStatus;
///
/// assert!(!KitImportStatus::default().is_running());
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
pub enum KitImportStatus {
    /// Nada a mostrar.
    #[default]
    Idle,
    /// Importando.
    Running {
        /// O nome do kit; o da pasta até o `kit.json` ser lido.
        name: String,
        /// Imagens já tratadas.
        done: usize,
        /// Imagens da pasta; `0` enquanto ela está sendo listada.
        total: usize,
    },
    /// O kit está gravado.
    Done(KitSummary),
    /// O kit não foi gravado, e a lista ficou como estava.
    Failed(KitFailure),
}

impl KitImportStatus {
    /// Se há um trabalho em andamento ("Importar kit…" fica desabilitado).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::state::KitImportStatus;
    ///
    /// let name = "Gelo".to_owned();
    /// assert!(KitImportStatus::Running { name, done: 0, total: 3 }.is_running());
    /// ```
    #[must_use]
    pub const fn is_running(&self) -> bool {
        matches!(self, Self::Running { .. })
    }
}

/// Os kits deste computador, como o índice os tinha na última leitura.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::InMemoryKitStore;
/// use daidalos_app::state::KitCatalog;
///
/// let catalog = KitCatalog::read(&InMemoryKitStore::default());
/// assert_eq!(catalog, KitCatalog::Ready(Vec::new()));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum KitCatalog {
    /// Os kits, em ordem alfabética.
    Ready(Vec<Kit>),
    /// O índice existe e não pôde ser lido.
    Unreadable,
}

impl KitCatalog {
    /// Lê o índice; a falha vira [`KitCatalog::Unreadable`], com `warn`.
    ///
    /// # Examples
    ///
    /// Ver [`KitCatalog`].
    #[must_use]
    pub fn read(store: &dyn KitStore) -> Self {
        match store.list() {
            Ok(kits) => Self::Ready(kits),
            Err(error) => unreadable_index(&error),
        }
    }

    /// Os kits lidos; nenhum quando o índice está ilegível.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::state::KitCatalog;
    ///
    /// assert!(KitCatalog::Unreadable.kits().is_empty());
    /// ```
    #[must_use]
    pub fn kits(&self) -> &[Kit] {
        match self {
            Self::Ready(kits) => kits,
            Self::Unreadable => &[],
        }
    }
}

fn unreadable_index(error: &KitStoreError) -> KitCatalog {
    tracing::warn!(%error, "kit index could not be read");
    KitCatalog::Unreadable
}

/// Quantas vezes o catálogo foi relido desde que o app abriu. Quem guarda algo
/// derivado das imagens dos kits (miniatura, objeto ausente) refaz quando muda.
///
/// # Examples
///
/// ```
/// use daidalos_app::state::KitRevision;
///
/// assert_eq!(KitRevision::default().next(), KitRevision::default().next());
/// assert_ne!(KitRevision::default(), KitRevision::default().next());
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KitRevision(u64);

impl KitRevision {
    /// A revisão seguinte.
    ///
    /// # Examples
    ///
    /// Ver [`KitRevision`].
    #[must_use]
    pub const fn next(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}

/// Uma notícia do trabalho de número `job`.
pub(super) struct KitJobEvent {
    pub(super) job: u64,
    pub(super) update: KitJobUpdate,
}

pub(super) enum KitJobUpdate {
    Progress {
        name: String,
        done: usize,
        total: usize,
    },
    Finished(Result<KitSummary, KitFailure>),
}

/// O lado do trabalho que fala com o driver. Descartado sem terminar (pânico,
/// thread que não abriu), avisa a falha: a tela nunca fica presa em `Running`.
pub(super) struct KitReporter {
    job: u64,
    events: UnboundedSender<KitJobEvent>,
    finished: bool,
}

impl KitReporter {
    pub(super) fn new(job: u64, events: UnboundedSender<KitJobEvent>) -> Self {
        Self {
            job,
            events,
            finished: false,
        }
    }

    fn progress(&self, progress: KitProgress<'_>) {
        self.send(KitJobUpdate::Progress {
            name: progress.name.to_owned(),
            done: progress.done,
            total: progress.total,
        });
    }

    fn finish(&mut self, outcome: Result<KitSummary, KitImportError>) {
        self.finished = true;
        self.send(KitJobUpdate::Finished(outcome.map_err(KitFailure::Import)));
    }

    fn send(&self, update: KitJobUpdate) {
        let job = self.job;
        // Sem quem ouça (o app está fechando) não há o que avisar.
        let _ = self.events.send(KitJobEvent { job, update });
    }
}

impl Drop for KitReporter {
    fn drop(&mut self) {
        if !self.finished {
            self.send(KitJobUpdate::Finished(Err(KitFailure::Interrupted)));
        }
    }
}

/// Tudo o que o trabalho leva para a outra thread.
pub(super) struct KitWork {
    pub(super) folder: Arc<dyn KitFolder>,
    pub(super) objects: Arc<dyn ObjectStore + Send + Sync>,
    pub(super) textures: Arc<dyn TextureStore + Send + Sync>,
    pub(super) kits: Arc<dyn KitStore>,
    pub(super) cancelled: Arc<AtomicBool>,
    /// Uma importação por vez: a seguinte espera a cancelada largar a imagem
    /// em que está.
    pub(super) turn: Arc<Mutex<()>>,
}

impl KitWork {
    pub(super) fn run(self, mut reporter: KitReporter) {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let ports = KitImportPorts {
            folder: &*self.folder,
            objects: &*self.objects,
            textures: &*self.textures,
            kits: &*self.kits,
        };
        let outcome = import_kit(&ports, &self.cancelled, |step| reporter.progress(step));
        if let Err(error) = &outcome {
            import_failed(error);
        }
        reporter.finish(outcome);
    }
}

fn import_failed(error: &KitImportError) {
    tracing::warn!(%error, "kit was not imported");
}
