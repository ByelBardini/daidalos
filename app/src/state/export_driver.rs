//! Roda a exportação fora da thread da interface: pergunta o destino, lê as
//! imagens do mapa, entrega o trabalho ao executor, publica cada estado no
//! `Signal<ExportStatus>` que a faixa lê e lembra as escolhas da sessão.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use daidalos_core::document::MapDocument;
use daidalos_core::export::{ExportOptions, ExportReport};
use dioxus::prelude::{ReadableExt, Signal, WritableExt};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use super::export_job::{
    ExportExecutor, ExportFailure, ExportRequest, ExportStatus, ExportWork, JobEvent, JobUpdate,
    Reporter,
};
use crate::editor::export_options::ExportMemory;
use crate::services::{
    ExportSink, ObjectStore, PackRenderAssets, SaveKind, SavePicker, TextureStore,
    suggested_file_stem,
};

/// O I/O de que a exportação precisa, cada um atrás da sua porta.
#[derive(Clone)]
pub struct ExportPorts {
    /// O "Salvar como".
    pub picker: Arc<dyn SavePicker>,
    /// Onde a imagem é gravada.
    pub sink: Arc<dyn ExportSink>,
    /// As texturas importadas.
    pub textures: Arc<dyn TextureStore>,
    /// Os objetos importados.
    pub objects: Arc<dyn ObjectStore>,
    /// Onde o trabalho roda.
    pub executor: Arc<dyn ExportExecutor>,
}

/// O trabalho que está valendo.
struct CurrentJob {
    id: u64,
    request: Arc<ExportRequest>,
    cancelled: Arc<AtomicBool>,
}

#[derive(Default)]
struct Jobs {
    started: u64,
    current: Option<CurrentJob>,
    /// Há um "Salvar como" sem resposta.
    choosing: bool,
}

/// Dono da exportação enquanto o app vive, uma por vez. Clonar divide o mesmo
/// estado. [`ExportDriver::run`] tem de rodar numa tarefa que sobreviva à
/// troca de tela, senão a faixa não anda.
///
/// # Examples
///
/// ```no_run
/// use daidalos_app::state::ExportDriver;
///
/// async fn follow_exports(driver: ExportDriver) {
///     driver.run().await;
/// }
/// ```
#[derive(Clone)]
pub struct ExportDriver {
    ports: ExportPorts,
    status: Signal<ExportStatus>,
    memory: Signal<ExportMemory>,
    sender: UnboundedSender<JobEvent>,
    events: Arc<Mutex<Option<UnboundedReceiver<JobEvent>>>>,
    jobs: Arc<Mutex<Jobs>>,
    turn: Arc<Mutex<()>>,
}

impl PartialEq for ExportDriver {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.jobs, &other.jobs)
    }
}

fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

impl ExportDriver {
    /// Liga as portas ao estado e à memória das escolhas.
    ///
    /// # Examples
    ///
    /// Ver [`ExportDriver`].
    #[must_use]
    pub fn new(
        ports: ExportPorts,
        status: Signal<ExportStatus>,
        memory: Signal<ExportMemory>,
    ) -> Self {
        let (sender, events) = unbounded_channel();
        Self {
            ports,
            status,
            memory,
            sender,
            events: Arc::new(Mutex::new(Some(events))),
            jobs: Arc::default(),
            turn: Arc::default(),
        }
    }

    /// "Exportar…": pergunta o destino, sugerindo `suggested` sem o que o
    /// Windows recusa, e gera uma cópia de `document`. Desistir no diálogo não
    /// muda nada; com um trabalho rodando ou o diálogo já aberto, nada.
    ///
    /// # Examples
    ///
    /// Ver [`ExportDriver`].
    pub async fn start(&self, document: &MapDocument, options: ExportOptions, suggested: &str) {
        let kind = SaveKind::Image(options.format);
        self.start_as(kind, document, options, suggested).await;
    }

    /// "Exportar…" no formato Lorkarium: como [`ExportDriver::start`], gravando
    /// o `.lkmap`.
    ///
    /// # Examples
    ///
    /// Ver [`ExportDriver`].
    pub async fn start_lorkarium(
        &self,
        document: &MapDocument,
        options: ExportOptions,
        suggested: &str,
    ) {
        self.start_as(SaveKind::Lorkarium, document, options, suggested)
            .await;
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "o tipo mais o que o pedido público já recebe"
    )]
    async fn start_as(
        &self,
        kind: SaveKind,
        document: &MapDocument,
        options: ExportOptions,
        suggested: &str,
    ) {
        if self.is_running() {
            return;
        }
        let Some(destination) = self.ask_destination(suggested, kind).await else {
            return;
        };
        self.remember(kind, &options);
        let request = ExportRequest {
            destination,
            kind,
            document: document.clone(),
            options,
        };
        self.launch(Arc::new(request));
    }

    /// Um "Salvar como" por vez: o segundo pedido não abre outro.
    async fn ask_destination(&self, suggested: &str, kind: SaveKind) -> Option<PathBuf> {
        if std::mem::replace(&mut lock(&self.jobs).choosing, true) {
            return None;
        }
        let stem = suggested_file_stem(suggested);
        let destination = self.ports.picker.pick(&stem, kind).await;
        lock(&self.jobs).choosing = false;
        destination
    }

    /// "Cancelar": o trabalho para sem gravar e a faixa some.
    ///
    /// # Examples
    ///
    /// Ver [`ExportDriver`].
    pub fn cancel(&self) {
        let Some(job) = lock(&self.jobs).current.take() else {
            return;
        };
        job.cancelled.store(true, Ordering::SeqCst);
        self.publish(ExportStatus::Idle);
    }

    /// "Tentar de novo": refaz o que falhou, com o mesmo destino.
    ///
    /// # Examples
    ///
    /// Ver [`ExportDriver`].
    pub fn retry(&self) {
        let request = match &*self.status.peek() {
            ExportStatus::Failed { request, .. } => Arc::clone(request),
            _ => return,
        };
        self.launch(request);
    }

    /// "Fechar": tira da faixa o que já terminou.
    ///
    /// # Examples
    ///
    /// Ver [`ExportDriver`].
    pub fn dismiss(&self) {
        if !self.is_running() {
            self.publish(ExportStatus::Idle);
        }
    }

    /// Leva ao estado o que os trabalhos vão avisando. Não termina; só a
    /// primeira chamada ouve.
    ///
    /// # Examples
    ///
    /// Ver [`ExportDriver`].
    pub async fn run(&self) {
        let Some(mut events) = lock(&self.events).take() else {
            return;
        };
        while let Some(event) = events.recv().await {
            self.apply(&event);
        }
    }

    fn is_running(&self) -> bool {
        lock(&self.jobs).current.is_some()
    }

    fn remember(&self, kind: SaveKind, options: &ExportOptions) {
        let before = *self.memory.peek();
        let remembered = match kind {
            SaveKind::Image(_) => before.remember(options),
            SaveKind::Lorkarium => before.remember_lorkarium(options),
        };
        let mut memory = self.memory;
        memory.set(remembered);
    }

    fn publish(&self, next: ExportStatus) {
        let mut status = self.status;
        status.set(next);
    }

    /// As imagens são lidas aqui: as portas de textura e de objeto não saem da
    /// thread da interface.
    fn launch(&self, request: Arc<ExportRequest>) {
        let textures = self.ports.textures.as_ref();
        let objects = self.ports.objects.as_ref();
        let work = ExportWork {
            assets: PackRenderAssets::load(&request.document, textures, objects),
            sink: Arc::clone(&self.ports.sink),
            turn: Arc::clone(&self.turn),
            request: Arc::clone(&request),
        };
        let reporter = self.enlist(request);
        self.ports
            .executor
            .run(Box::new(move || work.run(reporter)));
    }

    /// Faz de `request` o trabalho que vale e devolve quem fala por ele.
    fn enlist(&self, request: Arc<ExportRequest>) -> Reporter {
        self.publish(ExportStatus::Running {
            file_name: request.file_name(),
            percent: 0,
        });
        let cancelled = Arc::new(AtomicBool::new(false));
        let mut jobs = lock(&self.jobs);
        jobs.started += 1;
        let id = jobs.started;
        jobs.current = Some(CurrentJob {
            id,
            request,
            cancelled: Arc::clone(&cancelled),
        });
        Reporter::new(id, self.sender.clone(), cancelled)
    }

    /// Um trabalho cancelado ou antigo não fala mais pelo estado.
    fn apply(&self, event: &JobEvent) {
        match event.update {
            JobUpdate::Progress(percent) => self.advance(event.job, percent),
            JobUpdate::Finished(outcome) => self.finish(event.job, outcome),
        }
    }

    fn advance(&self, job: u64, percent: u8) {
        let file_name = match lock(&self.jobs).current.as_ref() {
            Some(current) if current.id == job => current.request.file_name(),
            _ => return,
        };
        self.publish(ExportStatus::Running { file_name, percent });
    }

    fn finish(&self, job: u64, outcome: Result<ExportReport, ExportFailure>) {
        let finished = lock(&self.jobs)
            .current
            .take_if(|current| current.id == job);
        if let Some(current) = finished {
            self.publish(ended(current.request, outcome));
        }
    }
}

/// O estado de um trabalho que terminou.
fn ended(
    request: Arc<ExportRequest>,
    outcome: Result<ExportReport, ExportFailure>,
) -> ExportStatus {
    let file_name = request.file_name();
    match outcome {
        Ok(report) => ExportStatus::Done {
            path: request.destination.clone(),
            file_name,
            missing_objects: report.missing_objects,
        },
        Err(reason) => ExportStatus::Failed {
            file_name,
            reason,
            request,
        },
    }
}

#[cfg(test)]
mod tests;
