//! Onde a imagem é gravada: num `<destino>.part`, que só vira o destino no
//! [`ExportFile::commit`]. Cancelar ou falhar não deixa arquivo pela metade
//! nem estraga o que já existia.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// O destino não pôde ser gravado. `cause` guarda o `ErrorKind` (disco cheio,
/// sem permissão).
#[derive(Debug, thiserror::Error)]
#[error("export file {path} must be writable, failed: {cause}")]
pub struct SinkError {
    /// O destino pedido.
    pub path: PathBuf,
    /// O erro do sistema.
    #[source]
    pub cause: io::Error,
}

impl SinkError {
    fn at(path: &Path, cause: io::Error) -> Self {
        Self {
            path: path.to_path_buf(),
            cause,
        }
    }
}

/// Um arquivo sendo exportado; descartado sem [`ExportFile::commit`], some.
pub trait ExportFile: Write + Send {
    /// Põe o que foi escrito no lugar do destino.
    ///
    /// # Errors
    ///
    /// [`SinkError`] citando o destino, que fica como estava.
    fn commit(self: Box<Self>) -> Result<(), SinkError>;
}

/// Porta de onde a exportação grava. `Send + Sync`: o trabalho roda fora da
/// thread da interface.
pub trait ExportSink: Send + Sync {
    /// Começa a gravar `destination`, sem tocar no que existe nele.
    ///
    /// # Errors
    ///
    /// [`SinkError`] citando o destino.
    fn open(&self, destination: &Path) -> Result<Box<dyn ExportFile>, SinkError>;
}

/// Grava no disco.
///
/// # Examples
///
/// ```
/// use std::io::Write;
///
/// use daidalos_app::services::{ExportSink, LocalExportSink};
///
/// let target = std::env::temp_dir().join(format!("daidalos-doc-{}.png", std::process::id()));
/// let mut file = LocalExportSink.open(&target)?;
/// file.write_all(b"imagem")?;
/// file.commit()?;
/// assert_eq!(std::fs::read(&target)?, b"imagem");
/// # std::fs::remove_file(&target)?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct LocalExportSink;

impl ExportSink for LocalExportSink {
    fn open(&self, destination: &Path) -> Result<Box<dyn ExportFile>, SinkError> {
        let part = part_path(destination);
        let file = File::create(&part).map_err(|cause| SinkError::at(destination, cause))?;
        Ok(Box::new(PartFile {
            destination: destination.to_path_buf(),
            part,
            file: Some(file),
        }))
    }
}

fn part_path(destination: &Path) -> PathBuf {
    let mut part = destination.as_os_str().to_owned();
    part.push(".part");
    PathBuf::from(part)
}

struct PartFile {
    destination: PathBuf,
    part: PathBuf,
    /// `None` depois de fechado.
    file: Option<File>,
}

impl PartFile {
    fn open_file(&mut self) -> io::Result<&mut File> {
        self.file
            .as_mut()
            .ok_or_else(|| io::Error::other("export file already closed"))
    }

    /// Leva os bytes ao disco e troca o destino de uma vez.
    fn publish(&mut self) -> io::Result<()> {
        self.open_file()?.sync_all()?;
        // O Windows só renomeia com folga um arquivo já fechado.
        self.file = None;
        std::fs::rename(&self.part, &self.destination)
    }
}

impl Write for PartFile {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.open_file()?.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.open_file()?.flush()
    }
}

impl ExportFile for PartFile {
    fn commit(mut self: Box<Self>) -> Result<(), SinkError> {
        self.publish()
            .map_err(|cause| SinkError::at(&self.destination, cause))
    }
}

impl Drop for PartFile {
    fn drop(&mut self) {
        self.file = None;
        // Depois do `commit` o `.part` não existe mais.
        match std::fs::remove_file(&self.part) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                part_left_behind(&self.part, &error);
            }
            _ => {}
        }
    }
}

fn part_left_behind(part: &Path, error: &io::Error) {
    tracing::warn!(%error, part = %part.display(), "unfinished export file could not be removed");
}

/// Fake de teste: guarda na memória o que foi confirmado.
///
/// # Examples
///
/// ```
/// use std::io::Write;
/// use std::path::Path;
///
/// use daidalos_app::services::{ExportSink, InMemoryExportSink};
///
/// let sink = InMemoryExportSink::default();
/// let mut file = sink.open(Path::new("a.png"))?;
/// file.write_all(b"imagem")?;
/// assert_eq!(sink.committed(Path::new("a.png")), None);
/// file.commit()?;
/// assert_eq!(sink.committed(Path::new("a.png")), Some(b"imagem".to_vec()));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Default)]
pub struct InMemoryExportSink {
    disk: Arc<Mutex<Disk>>,
}

#[derive(Debug, Default)]
struct Disk {
    committed: HashMap<PathBuf, Vec<u8>>,
    discarded: usize,
    failure: Option<io::ErrorKind>,
}

fn lock(disk: &Mutex<Disk>) -> MutexGuard<'_, Disk> {
    disk.lock().unwrap_or_else(PoisonError::into_inner)
}

impl InMemoryExportSink {
    /// Um fake cuja primeira escrita falha com `kind`; as seguintes passam.
    #[must_use]
    pub fn failing_once(kind: io::ErrorKind) -> Self {
        let sink = Self::default();
        lock(&sink.disk).failure = Some(kind);
        sink
    }

    /// O que foi confirmado em `destination`.
    #[must_use]
    pub fn committed(&self, destination: &Path) -> Option<Vec<u8>> {
        lock(&self.disk).committed.get(destination).cloned()
    }

    /// Quantos arquivos foram descartados sem confirmar.
    #[must_use]
    pub fn discarded(&self) -> usize {
        lock(&self.disk).discarded
    }
}

impl ExportSink for InMemoryExportSink {
    fn open(&self, destination: &Path) -> Result<Box<dyn ExportFile>, SinkError> {
        Ok(Box::new(MemoryFile {
            disk: Arc::clone(&self.disk),
            destination: destination.to_path_buf(),
            bytes: Vec::new(),
            committed: false,
        }))
    }
}

struct MemoryFile {
    disk: Arc<Mutex<Disk>>,
    destination: PathBuf,
    bytes: Vec<u8>,
    committed: bool,
}

impl Write for MemoryFile {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if let Some(kind) = lock(&self.disk).failure.take() {
            return Err(kind.into());
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl ExportFile for MemoryFile {
    fn commit(mut self: Box<Self>) -> Result<(), SinkError> {
        self.committed = true;
        let bytes = std::mem::take(&mut self.bytes);
        lock(&self.disk)
            .committed
            .insert(self.destination.clone(), bytes);
        Ok(())
    }
}

impl Drop for MemoryFile {
    fn drop(&mut self) {
        if !self.committed {
            lock(&self.disk).discarded += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempFolder(PathBuf);

    impl TempFolder {
        fn new(name: &str) -> Self {
            let id = std::process::id();
            let root = std::env::temp_dir().join(format!("daidalos-sink-{name}-{id}"));
            std::fs::create_dir_all(&root).expect("temp dir is writable");
            Self(root)
        }

        fn names(&self) -> Vec<String> {
            let mut names: Vec<String> = std::fs::read_dir(&self.0)
                .expect("folder exists")
                .map(|entry| entry.expect("readable").file_name())
                .map(|name| name.to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for TempFolder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn written(destination: &Path, bytes: &[u8]) -> Box<dyn ExportFile> {
        let mut file = LocalExportSink
            .open(destination)
            .expect("destination opens");
        file.write_all(bytes).expect("temp dir is writable");
        file
    }

    #[test]
    fn commit_replaces_the_whole_old_file() {
        let folder = TempFolder::new("commit");
        let target = folder.0.join("mapa.png");
        std::fs::write(&target, b"antigo e bem mais comprido").expect("writable");
        written(&target, b"novo").commit().expect("commits");
        assert_eq!(std::fs::read(&target).expect("exists"), b"novo");
        assert_eq!(folder.names(), ["mapa.png"]);
    }

    #[test]
    fn without_commit_the_old_file_stays_and_the_part_goes_away() {
        let folder = TempFolder::new("discard");
        let target = folder.0.join("mapa.png");
        std::fs::write(&target, b"antigo").expect("writable");
        let file = written(&target, b"pela metade");
        assert_eq!(folder.names(), ["mapa.png", "mapa.png.part"]);
        drop(file);
        assert_eq!(std::fs::read(&target).expect("exists"), b"antigo");
        assert_eq!(folder.names(), ["mapa.png"]);
    }

    #[test]
    fn a_destination_that_cannot_be_opened_is_cited() {
        let folder = TempFolder::new("blocked");
        let blocker = folder.0.join("arquivo");
        std::fs::write(&blocker, b"not a folder").expect("writable");
        let target = blocker.join("mapa.png");
        let error = LocalExportSink
            .open(&target)
            .err()
            .expect("parent is a file");
        assert_eq!(error.path, target);
        assert!(error.to_string().contains("mapa.png"), "{error}");
    }

    #[test]
    fn a_commit_that_fails_cites_the_destination_and_leaves_no_part() {
        let folder = TempFolder::new("rename");
        let target = folder.0.join("pasta.png");
        std::fs::create_dir(&target).expect("writable");
        let error = written(&target, b"novo")
            .commit()
            .expect_err("a folder is in the way");
        assert_eq!(error.path, target);
        assert_eq!(folder.names(), ["pasta.png"]);
    }

    #[test]
    fn in_memory_sink_keeps_only_what_was_committed() {
        let sink = InMemoryExportSink::default();
        let target = Path::new("mapa.png");
        let mut file = sink.open(target).expect("opens");
        file.write_all(b"cancelado").expect("memory");
        drop(file);
        assert_eq!((sink.committed(target), sink.discarded()), (None, 1));
        let mut file = sink.open(target).expect("opens");
        file.write_all(b"pronto").expect("memory");
        file.commit().expect("commits");
        assert_eq!(sink.committed(target), Some(b"pronto".to_vec()));
        assert_eq!(sink.discarded(), 1);
    }

    #[test]
    fn failing_sink_reports_the_kind_once() {
        let sink = InMemoryExportSink::failing_once(io::ErrorKind::StorageFull);
        let mut file = sink.open(Path::new("a.png")).expect("opens");
        let error = file.write_all(b"x").expect_err("disk full");
        assert_eq!(error.kind(), io::ErrorKind::StorageFull);
        assert!(file.write_all(b"x").is_ok());
    }
}
