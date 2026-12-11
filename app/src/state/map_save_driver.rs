//! Executa o [`MapAutosave`] contra o `LibraryRepository`: vigia a revisão do
//! mapa em edição, dorme até o prazo, grava o documento daquela revisão e
//! publica cada estado no `Signal<MapAutosave>` que a moldura lê.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use daidalos_api::library::MapId;
use daidalos_api::maps::SaveMapDocumentRequest;
use dioxus::prelude::{ReadableExt, Signal, WritableExt};
use tokio::runtime::Handle;
use tokio::sync::{Notify, watch};
use tokio::time::Instant;

use super::map_autosave::{MapAutosave, SaveJob, SaveStatus};
use crate::editor::map_editing::MapEditing;
use crate::services::{LibraryFailure, LibraryRepository};

/// O que o driver salva: o mapa, o documento em edição e o estado do autosave.
#[derive(Clone, Copy)]
pub struct MapSaveTarget {
    /// O mapa gravado.
    pub map: Signal<MapId>,
    /// O documento em edição (`None` antes de abrir).
    pub editing: Signal<Option<MapEditing>>,
    /// O estado que a barra e o aviso leem.
    pub autosave: Signal<MapAutosave>,
}

type SaveOutcome = Result<u64, LibraryFailure>;

/// A gravação a caminho e a resposta dela, quando vier.
#[derive(Clone)]
struct InFlight {
    job: SaveJob,
    outcome: watch::Receiver<Option<SaveOutcome>>,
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
    repository: Arc<dyn LibraryRepository>,
    target: MapSaveTarget,
    wake: Arc<Notify>,
    in_flight: Arc<Mutex<Option<InFlight>>>,
}

impl PartialEq for MapSaveDriver {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.wake, &other.wake)
    }
}

impl MapSaveDriver {
    /// Liga o driver ao repositório e ao mapa.
    ///
    /// # Examples
    ///
    /// Ver [`MapSaveDriver`].
    #[must_use]
    pub fn new(repository: Arc<dyn LibraryRepository>, target: MapSaveTarget) -> Self {
        Self {
            repository,
            target,
            wake: Arc::new(Notify::new()),
            in_flight: Arc::default(),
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
                self.start(job);
                self.finish_in_flight().await;
                continue;
            }
            self.sleep_until_due().await;
        }
    }

    /// Salva já o que falta e espera a resposta, para sair: `true` quando
    /// tudo está gravado; `false` quando falhou ou parou com mudança.
    ///
    /// # Examples
    ///
    /// Ver [`MapSaveDriver`].
    pub async fn flush(&self) -> bool {
        loop {
            self.observe();
            let status = self.target.autosave.peek().status();
            match status {
                SaveStatus::Saving => self.finish_in_flight().await,
                SaveStatus::Pending => self.start_now(),
                _ => return self.target.autosave.peek().is_clean(),
            }
        }
    }

    /// O [`MapSaveDriver::flush`] sem devolver a thread, para o fechamento da
    /// janela: a resposta precisa existir antes de ela fechar, e uma webview
    /// minimizada ou escondida para de rodar o `VirtualDom`. Pede o runtime
    /// de várias threads (o do `dioxus-desktop`).
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use daidalos_app::state::MapSaveDriver;
    ///
    /// fn may_close(driver: &MapSaveDriver) -> bool {
    ///     driver.flush_blocking()
    /// }
    /// ```
    #[must_use]
    pub fn flush_blocking(&self) -> bool {
        tokio::task::block_in_place(|| Handle::current().block_on(self.flush()))
    }

    fn start_now(&self) {
        let mut autosave = self.target.autosave;
        autosave.write().retry_now(Instant::now());
        if let Some(job) = self.take_due() {
            self.start(job);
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

    /// Grava numa tarefa própria do tokio: anda mesmo sem ninguém esperando.
    fn start(&self, job: SaveJob) {
        let (answer, outcome) = watch::channel(None);
        let write = self.write_of(job);
        tokio::spawn(async move {
            // Sem quem espere (a moldura saiu), a gravação vale do mesmo jeito.
            let _ = answer.send(Some(write.await));
        });
        *self.slot() = Some(InFlight { job, outcome });
    }

    /// O documento é lido aqui, antes de qualquer `await`: é o da revisão do
    /// `job`.
    fn write_of(&self, job: SaveJob) -> impl Future<Output = SaveOutcome> + Send + 'static {
        let editing = self.target.editing.peek();
        let document = editing.as_ref().map(|state| state.document().clone());
        let map = self.target.map.peek().clone();
        let repository = Arc::clone(&self.repository);
        async move {
            let document = document.ok_or(LibraryFailure::Unexpected)?;
            let request = SaveMapDocumentRequest::new(job.doc_version, document);
            let summary = repository.save_map_document(&map, &request).await?;
            Ok(summary.doc_version)
        }
    }

    /// Espera a gravação a caminho, se há uma, e anota o resultado.
    async fn finish_in_flight(&self) {
        let Some(mut waiting) = self.slot().clone() else {
            return;
        };
        let answered = waiting.outcome.wait_for(Option::is_some).await;
        let outcome = answered.ok().and_then(|answer| *answer);
        self.settle(&waiting, outcome.unwrap_or(Err(LibraryFailure::Unexpected)));
    }

    /// O laço e o `flush` podem esperar a mesma gravação: só o primeiro anota.
    fn settle(&self, finished: &InFlight, outcome: SaveOutcome) {
        let settled = self
            .slot()
            .take_if(|current| current.outcome.same_channel(&finished.outcome));
        if settled.is_none() {
            return;
        }
        let now = Instant::now();
        let mut autosave = self.target.autosave;
        match outcome {
            Ok(doc_version) => autosave.write().saved(finished.job, doc_version, now),
            Err(failure) => self.apply_failure(finished.job, failure, now),
        }
        self.wake.notify_one();
    }

    fn slot(&self) -> MutexGuard<'_, Option<InFlight>> {
        self.in_flight
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn apply_failure(&self, job: SaveJob, failure: LibraryFailure, now: Instant) {
        tracing::warn!(%failure, revision = job.revision, "map autosave failed");
        let mut autosave = self.target.autosave;
        autosave.write().failed(job, &failure, now);
    }
}

#[cfg(test)]
mod tests;
