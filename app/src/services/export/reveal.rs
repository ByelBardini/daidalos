//! "Mostrar na pasta": abre o Explorer com o arquivo selecionado.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// O Explorer não pôde ser aberto.
#[derive(Debug, thiserror::Error)]
#[error("file explorer must start to show {path}, failed: {cause}")]
pub struct RevealError {
    /// O arquivo que seria mostrado.
    pub path: PathBuf,
    /// O erro do sistema.
    #[source]
    pub cause: std::io::Error,
}

/// Porta de "Mostrar na pasta".
pub trait FileRevealer {
    /// Abre a pasta de `path` com o arquivo selecionado.
    ///
    /// # Errors
    ///
    /// [`RevealError`] quando o programa não inicia.
    fn reveal(&self, path: &Path) -> Result<(), RevealError>;
}

/// `explorer /select,"<caminho>"`, sem shell.
///
/// # Examples
///
/// ```no_run
/// use std::path::Path;
///
/// use daidalos_app::services::{ExplorerFileRevealer, FileRevealer};
///
/// ExplorerFileRevealer.reveal(Path::new(r"C:\mapas\cripta.png"))?;
/// # Ok::<(), daidalos_app::services::RevealError>(())
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct ExplorerFileRevealer;

impl FileRevealer for ExplorerFileRevealer {
    fn reveal(&self, path: &Path) -> Result<(), RevealError> {
        let mut command = Command::new("explorer");
        pass_verbatim(&mut command, select_argument(path));
        // O Explorer sai com código 1 mesmo quando abre: só importa que inicie.
        command.spawn().map(drop).map_err(|cause| RevealError {
            path: path.to_path_buf(),
            cause,
        })
    }
}

/// O caminho vai entre aspas: o Explorer corta na vírgula um caminho solto.
/// Um nome de arquivo do Windows não pode conter aspas.
fn select_argument(path: &Path) -> OsString {
    let mut argument = OsString::from("/select,\"");
    argument.push(path);
    argument.push("\"");
    argument
}

/// Sem o escape do Rust, que poria o `/select,` dentro das aspas.
#[cfg(windows)]
fn pass_verbatim(command: &mut Command, argument: OsString) {
    use std::os::windows::process::CommandExt as _;
    command.raw_arg(argument);
}

#[cfg(not(windows))]
fn pass_verbatim(command: &mut Command, argument: OsString) {
    command.arg(argument);
}

/// Fake de teste: guarda os caminhos pedidos.
///
/// # Examples
///
/// ```
/// use std::path::Path;
///
/// use daidalos_app::services::{FileRevealer, RecordingFileRevealer};
///
/// let revealer = RecordingFileRevealer::default();
/// revealer.reveal(Path::new("a.png"))?;
/// assert_eq!(revealer.revealed(), [Path::new("a.png")]);
/// # Ok::<(), daidalos_app::services::RevealError>(())
/// ```
#[derive(Debug, Default)]
pub struct RecordingFileRevealer {
    paths: Mutex<Vec<PathBuf>>,
}

impl RecordingFileRevealer {
    /// Os caminhos pedidos, em ordem.
    #[must_use]
    pub fn revealed(&self) -> Vec<PathBuf> {
        self.paths().clone()
    }

    fn paths(&self) -> MutexGuard<'_, Vec<PathBuf>> {
        self.paths.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl FileRevealer for RecordingFileRevealer {
    fn reveal(&self, path: &Path) -> Result<(), RevealError> {
        self.paths().push(path.to_path_buf());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_path_with_space_and_comma_is_quoted_whole() {
        let path = Path::new(r"C:\Meus mapas\sala 1, norte.png");
        assert_eq!(
            select_argument(path),
            OsString::from(r#"/select,"C:\Meus mapas\sala 1, norte.png""#)
        );
    }

    #[test]
    fn recording_revealer_keeps_the_path_with_space_and_comma() {
        let revealer = RecordingFileRevealer::default();
        let path = Path::new(r"C:\Meus mapas\sala 1, norte.png");
        revealer.reveal(path).expect("the fake never fails");
        assert_eq!(revealer.revealed(), [path]);
    }
}
