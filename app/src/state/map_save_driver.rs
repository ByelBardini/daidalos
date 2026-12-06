//! Executa o [`MapAutosave`] contra o `LibraryRepository`: vigia a revisão do
//! mapa em edição, dorme até o prazo, manda o documento daquela revisão com o
//! token da sessão e publica cada estado no `Signal<MapAutosave>` que a
//! moldura lê.

use std::pin::pin;
use std::sync::Arc;

use daidalos_api::library::MapId;
use daidalos_api::maps::{MapSummary, SaveMapDocumentRequest};
use dioxus::prelude::{ReadableExt, Signal, WritableExt};
use tokio::sync::Notify;
use tokio::time::Instant;

use super::map_autosave::{AfterFailure, MapAutosave, SaveJob, SaveStatus};
use super::session_driver::SessionDriver;
use crate::editor::map_editing::MapEditing;
use crate::services::{LibraryFailure, LibraryRepository};

/// As portas do salvamento: o server e a sessão que dá o token.
#[derive(Clone)]
pub struct MapSavePorts {
    /// As rotas da biblioteca (`PUT /maps/{id}/document`).
    pub repository: Arc<dyn LibraryRepository>,
    /// A sessão: o token e o `expire()` no 401.
    pub session: SessionDriver,
}

/// O que o driver salva: o mapa, o documento em edição e o estado do autosave.
#[derive(Clone, Copy)]
pub struct MapSaveTarget {
    /// O mapa no server.
    pub map: Signal<MapId>,
    /// O documento em edição (`None` antes de abrir).
    pub editing: Signal<Option<MapEditing>>,
    /// O estado que a barra e o aviso leem.
    pub autosave: Signal<MapAutosave>,
}

/// Dono do autosave de um mapa aberto. Clonar divide o mesmo estado: a
/// moldura chama [`MapSaveDriver::edited`] a cada revisão nova e
/// [`MapSaveDriver::flush`] antes de sair enquanto [`MapSaveDriver::run`]
/// roda numa tarefa.
///
/// # Examples
///
/// ```no_run
/// use daidalos_app::state::MapSaveDriver;
///
/// async fn keep_saving(driver: MapSaveDriver) {
///     driver.run().await;
/// }
/// ```
#[derive(Clone)]
pub struct MapSaveDriver {
    ports: MapSavePorts,
    target: MapSaveTarget,
    wake: Arc<Notify>,
    settled: Arc<Notify>,
}

impl PartialEq for MapSaveDriver {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.wake, &other.wake)
    }
}

impl MapSaveDriver {
    /// Liga o driver às portas e ao mapa.
    ///
    /// # Examples
    ///
    /// Ver [`MapSaveDriver`].
    #[must_use]
    pub fn new(ports: MapSavePorts, target: MapSaveTarget) -> Self {
        Self {
            ports,
            target,
            wake: Arc::new(Notify::new()),
            settled: Arc::new(Notify::new()),
        }
    }

    /// O documento mudou: anota a revisão nova (o prazo vai a 2 s) e acorda o
    /// laço.
    ///
    /// # Examples
    ///
    /// Ver [`MapSaveDriver`].
    pub fn edited(&self) {
        self.observe();
        self.wake.notify_one();
    }

    /// "Tentar agora": o salvamento vence já.
    ///
    /// # Examples
    ///
    /// Ver [`MapSaveDriver`].
    pub fn retry_now(&self) {
        let mut autosave = self.target.autosave;
        autosave.write().retry_now(Instant::now());
        self.wake.notify_one();
    }

    /// O laço do autosave: salva o que vence e dorme até o próximo prazo ou
    /// uma edição. Não termina; a tarefa morre com a moldura.
    ///
    /// # Examples
    ///
    /// Ver [`MapSaveDriver`].
    pub async fn run(&self) {
        loop {
            self.observe();
            if let Some(job) = self.take_due() {
                self.save(job).await;
                continue;
            }
            self.sleep_until_due().await;
        }
    }

    /// Salva já o que falta e espera a resposta, para sair: `true` quando
    /// tudo está no server; `false` quando falhou ou parou com mudança.
    ///
    /// # Examples
    ///
    /// Ver [`MapSaveDriver`].
    pub async fn flush(&self) -> bool {
        loop {
            let mut settled = pin!(self.settled.notified());
            settled.as_mut().enable();
            self.observe();
            let status = self.target.autosave.peek().status();
            match status {
                SaveStatus::Saving => settled.await,
                SaveStatus::Pending => self.save_now().await,
                _ => return self.target.autosave.peek().is_clean(),
            }
        }
    }

    async fn save_now(&self) {
        let mut autosave = self.target.autosave;
        autosave.write().retry_now(Instant::now());
        if let Some(job) = self.take_due() {
            self.save(job).await;
        }
    }

    fn observe(&self) {
        let revision = self
            .target
            .editing
            .peek()
            .as_ref()
            .map(MapEditing::revision);
        let Some(revision) = revision else { return };
        if revision <= self.target.autosave.peek().latest_revision() {
            return;
        }
        let mut autosave = self.target.autosave;
        autosave.write().edited(revision, Instant::now());
    }

    fn take_due(&self) -> Option<SaveJob> {
        let now = Instant::now();
        let due_at = self.target.autosave.peek().due_at()?;
        if now < due_at {
            return None;
        }
        let mut autosave = self.target.autosave;
        autosave.write().due(now)
    }

    async fn sleep_until_due(&self) {
        let due_at = self.target.autosave.peek().due_at();
        let Some(due_at) = due_at else {
            self.wake.notified().await;
            return;
        };
        // Prazo vencido ou edição nova: os dois voltam ao laço.
        let _ = tokio::time::timeout_at(due_at, self.wake.notified()).await;
    }

    async fn save(&self, job: SaveJob) {
        let outcome = self.send(job).await;
        let now = Instant::now();
        let mut autosave = self.target.autosave;
        match outcome {
            Ok(summary) => autosave.write().saved(job, summary.doc_version, now),
            Err(failure) => self.apply_failure(job, failure, now),
        }
        self.settled.notify_waiters();
    }

    fn apply_failure(&self, job: SaveJob, failure: LibraryFailure, now: Instant) {
        tracing::warn!(%failure, revision = job.revision, "map autosave failed");
        let mut autosave = self.target.autosave;
        let after = autosave.write().failed(job, &failure, now);
        if after == AfterFailure::SessionExpired {
            self.ports.session.expire();
        }
    }

    /// O documento é lido antes do primeiro `await`: é o da revisão do `job`.
    async fn send(&self, job: SaveJob) -> Result<MapSummary, LibraryFailure> {
        let document = self
            .target
            .editing
            .peek()
            .as_ref()
            .map(|state| state.document().clone())
            .ok_or(LibraryFailure::Unexpected)?;
        let token = self
            .ports
            .session
            .current_token()
            .ok_or(LibraryFailure::Unauthenticated)?;
        let map = self.target.map.peek().clone();
        let request = SaveMapDocumentRequest::new(job.doc_version, document);
        self.ports
            .repository
            .save_map_document(&token, &map, &request)
            .await
    }
}

#[cfg(test)]
mod tests;
