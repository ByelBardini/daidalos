//! O estado de uma exportação ([`ExportStatus`]) e o trabalho que a gera fora
//! da thread da interface: grava pelo `ExportSink`, avisa o andamento por um
//! canal e só confirma o arquivo se ninguém pediu para parar.

use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use daidalos_core::document::MapDocument;
use daidalos_core::export::{
    ExportError, ExportOptions, ExportProgress, ExportReport, Flow, LorkariumError, export_image,
    export_lorkarium, export_master_image,
};
use tokio::sync::mpsc::UnboundedSender;

use crate::editor::export_options::is_master_image;
use crate::services::{ExportFile, ExportSink, PackRenderAssets, SaveKind, SinkError};

/// Um pedido de exportação: o que "Tentar de novo" refaz, com o mesmo destino
/// e a mesma cópia do mapa.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportRequest {
    /// Onde o arquivo é gravado.
    pub destination: PathBuf,
    /// Imagem ou `.lkmap`.
    pub kind: SaveKind,
    /// O mapa como estava no clique em "Exportar".
    pub document: MapDocument,
    /// As escolhas do diálogo.
    pub options: ExportOptions,
}

impl ExportRequest {
    /// O nome do arquivo, para a faixa.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::state::ExportRequest;
    ///
    /// fn title(request: &ExportRequest) -> String {
    ///     request.file_name()
    /// }
    /// # let _ = title;
    /// ```
    #[must_use]
    pub fn file_name(&self) -> String {
        let name = self.destination.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    }
}

/// Por que a exportação não saiu, no que a faixa sabe dizer.
///
/// # Examples
///
/// ```
/// use std::io;
///
/// use daidalos_app::state::ExportFailure;
///
/// let full = io::Error::from(io::ErrorKind::StorageFull);
/// assert_eq!(ExportFailure::from(&full), ExportFailure::DiskFull);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFailure {
    /// Não há espaço no disco.
    DiskFull,
    /// Sem permissão para gravar ali.
    Denied,
    /// A imagem não coube na memória.
    OutOfMemory,
    /// O resto, inclusive um trabalho que morreu no meio.
    Other,
}

impl From<&io::Error> for ExportFailure {
    fn from(error: &io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Self::DiskFull,
            io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => Self::Denied,
            _ => Self::Other,
        }
    }
}

impl From<&ExportError> for ExportFailure {
    fn from(error: &ExportError) -> Self {
        match error {
            ExportError::Write(cause) => Self::from(cause),
            ExportError::OutOfMemory { .. } => Self::OutOfMemory,
            _ => Self::Other,
        }
    }
}

impl From<&LorkariumError> for ExportFailure {
    fn from(error: &LorkariumError) -> Self {
        match error {
            LorkariumError::Export(cause) => Self::from(cause),
            _ => Self::Other,
        }
    }
}

/// O que a faixa de exportação mostra.
///
/// # Examples
///
/// ```
/// use daidalos_app::state::ExportStatus;
///
/// assert_eq!(ExportStatus::default(), ExportStatus::Idle);
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
pub enum ExportStatus {
    /// Nada a mostrar.
    #[default]
    Idle,
    /// Gerando.
    Running {
        /// O arquivo que vai sair.
        file_name: String,
        /// De 0 a 100.
        percent: u8,
    },
    /// O arquivo está gravado.
    Done {
        /// Onde, para "Mostrar na pasta".
        path: PathBuf,
        /// O nome dele.
        file_name: String,
        /// Objetos que ficaram de fora por não ter imagem.
        missing_objects: u32,
    },
    /// Não saiu, e o destino ficou como estava.
    Failed {
        /// O arquivo que não saiu.
        file_name: String,
        /// Por quê.
        reason: ExportFailure,
        /// O que "Tentar de novo" refaz.
        request: Arc<ExportRequest>,
    },
}

/// Porta de onde o trabalho roda.
pub trait ExportExecutor {
    /// Roda `job` sem prender quem chamou.
    fn run(&self, job: Box<dyn FnOnce() + Send>);
}

/// Cada exportação numa `std::thread` própria.
///
/// # Examples
///
/// ```
/// use daidalos_app::state::{ExportExecutor, ThreadExecutor};
///
/// let (answer, outcome) = std::sync::mpsc::channel();
/// ThreadExecutor.run(Box::new(move || answer.send(7).unwrap_or(())));
/// assert_eq!(outcome.recv(), Ok(7));
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct ThreadExecutor;

impl ExportExecutor for ThreadExecutor {
    fn run(&self, job: Box<dyn FnOnce() + Send>) {
        let spawned = std::thread::Builder::new()
            .name("export".to_owned())
            .spawn(job);
        // Sem thread, o `job` é descartado e o `Reporter` dele avisa a falha.
        if let Err(error) = spawned {
            thread_unavailable(&error);
        }
    }
}

fn thread_unavailable(error: &io::Error) {
    tracing::warn!(%error, "export thread could not start");
}

/// Uma notícia do trabalho de número `job`.
pub(super) struct JobEvent {
    pub(super) job: u64,
    pub(super) update: JobUpdate,
}

pub(super) enum JobUpdate {
    Progress(u8),
    Finished(Result<ExportReport, ExportFailure>),
}

/// O lado do trabalho que fala com o driver. Descartado sem [`Reporter::finish`]
/// (pânico, thread que não abriu), avisa a falha: a faixa nunca fica presa.
pub(super) struct Reporter {
    job: u64,
    events: UnboundedSender<JobEvent>,
    cancelled: Arc<AtomicBool>,
    percent: u8,
    finished: bool,
}

impl Reporter {
    pub(super) fn new(
        job: u64,
        events: UnboundedSender<JobEvent>,
        cancelled: Arc<AtomicBool>,
    ) -> Self {
        Self {
            job,
            events,
            cancelled,
            percent: 0,
            finished: false,
        }
    }

    fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    /// O driver já ignora o que um trabalho cancelado diz: o motivo não importa.
    fn ensure_wanted(&self) -> Result<(), ExportFailure> {
        if self.cancelled() {
            return Err(ExportFailure::Other);
        }
        Ok(())
    }

    fn send(&self, update: JobUpdate) {
        let job = self.job;
        // Sem quem ouça (o app está fechando) não há o que avisar.
        let _ = self.events.send(JobEvent { job, update });
    }

    fn finish(&mut self, outcome: Result<ExportReport, ExportFailure>) {
        self.finished = true;
        self.send(JobUpdate::Finished(outcome));
    }
}

impl ExportProgress for Reporter {
    fn report(&mut self, percent: u8) -> Flow {
        if self.cancelled() {
            return Flow::Cancel;
        }
        if percent > self.percent {
            self.percent = percent;
            self.send(JobUpdate::Progress(percent));
        }
        Flow::Continue
    }
}

impl Drop for Reporter {
    fn drop(&mut self) {
        if !self.finished {
            self.send(JobUpdate::Finished(Err(ExportFailure::Other)));
        }
    }
}

/// Tudo o que o trabalho leva para a outra thread.
pub(super) struct ExportWork {
    pub(super) request: Arc<ExportRequest>,
    pub(super) assets: PackRenderAssets,
    pub(super) sink: Arc<dyn ExportSink>,
    /// Um trabalho grava por vez: um cancelado larga o `.part` antes de o
    /// seguinte abrir o dele, que pode ser o mesmo.
    pub(super) turn: Arc<Mutex<()>>,
}

impl ExportWork {
    pub(super) fn run(self, mut reporter: Reporter) {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let outcome = self.write_file(&mut reporter);
        reporter.finish(outcome);
    }

    fn write_file(&self, reporter: &mut Reporter) -> Result<ExportReport, ExportFailure> {
        reporter.ensure_wanted()?;
        let opened = self.sink.open(&self.request.destination);
        let mut file = opened.map_err(|error| sink_failed(&error))?;
        let report = self.generate(reporter, &mut file)?;
        // `Flow::Cancel` só é ouvido entre as faixas: durante a codificação o
        // pedido de parar chega aqui, e o arquivo é descartado sem `commit`.
        reporter.ensure_wanted()?;
        file.commit().map_err(|error| sink_failed(&error))?;
        Ok(report)
    }
}

impl ExportWork {
    fn generate(
        &self,
        reporter: &mut Reporter,
        file: &mut Box<dyn ExportFile>,
    ) -> Result<ExportReport, ExportFailure> {
        match self.request.kind {
            SaveKind::Image(_) => self.image(reporter, file),
            SaveKind::Lorkarium => self.lorkarium(reporter, file),
        }
    }

    fn image(
        &self,
        reporter: &mut Reporter,
        file: &mut Box<dyn ExportFile>,
    ) -> Result<ExportReport, ExportFailure> {
        let (map, options) = (&self.request.document, &self.request.options);
        let report = if is_master_image(map, options) {
            export_master_image(map, options, &self.assets, reporter, file)
        } else {
            export_image(map, options, &self.assets, reporter, file)
        };
        report.map_err(|error| image_failed(&error))
    }

    fn lorkarium(
        &self,
        reporter: &mut Reporter,
        file: &mut Box<dyn ExportFile>,
    ) -> Result<ExportReport, ExportFailure> {
        let (map, options) = (&self.request.document, &self.request.options);
        let report = export_lorkarium(map, options, &self.assets, reporter, file);
        report.map_err(|error| lorkarium_failed(&error))
    }
}

fn lorkarium_failed(error: &LorkariumError) -> ExportFailure {
    tracing::warn!(%error, "export lkmap was not generated");
    ExportFailure::from(error)
}

fn sink_failed(error: &SinkError) -> ExportFailure {
    tracing::warn!(%error, "export file was not written");
    ExportFailure::from(&error.cause)
}

fn image_failed(error: &ExportError) -> ExportFailure {
    tracing::warn!(%error, "export image was not generated");
    ExportFailure::from(error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_io_kind_becomes_the_reason_the_strip_can_name() {
        let cases = [
            (io::ErrorKind::StorageFull, ExportFailure::DiskFull),
            (io::ErrorKind::QuotaExceeded, ExportFailure::DiskFull),
            (io::ErrorKind::PermissionDenied, ExportFailure::Denied),
            (io::ErrorKind::ReadOnlyFilesystem, ExportFailure::Denied),
            (io::ErrorKind::NotFound, ExportFailure::Other),
        ];
        for (kind, expected) in cases {
            let error = io::Error::from(kind);
            assert_eq!(ExportFailure::from(&error), expected, "{kind:?}");
        }
    }

    #[test]
    fn a_repeated_percent_is_told_once() {
        let (events, mut heard) = tokio::sync::mpsc::unbounded_channel();
        let mut reporter = Reporter::new(1, events, Arc::default());
        for percent in [10, 10, 30] {
            assert_eq!(reporter.report(percent), Flow::Continue);
        }
        let told: Vec<u8> = std::iter::from_fn(|| heard.try_recv().ok())
            .filter_map(|event| match event.update {
                JobUpdate::Progress(percent) => Some(percent),
                JobUpdate::Finished(_) => None,
            })
            .collect();
        assert_eq!(told, [10, 30]);
    }

    #[test]
    fn image_errors_keep_the_disk_and_memory_reasons() {
        let write = ExportError::Write(io::ErrorKind::StorageFull.into());
        let memory = ExportError::OutOfMemory { bytes: 8 };
        let encoder = ExportError::Encode {
            reason: "too big".to_owned(),
        };
        assert_eq!(ExportFailure::from(&write), ExportFailure::DiskFull);
        assert_eq!(ExportFailure::from(&memory), ExportFailure::OutOfMemory);
        assert_eq!(ExportFailure::from(&encoder), ExportFailure::Other);
    }
}
