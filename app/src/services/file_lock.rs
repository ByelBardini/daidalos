//! Trava entre processos em volta do ler-mudar-gravar dos índices JSON: a janela
//! e o `--mcp` gravam os mesmos arquivos.

use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

/// Trava exclusiva de um índice, num `<índice>.lock` ao lado. Exclui outros
/// processos e outras threads; solta no `drop`.
#[derive(Debug)]
#[must_use = "a trava solta assim que o valor é descartado"]
pub(crate) struct FileLock {
    _file: File,
}

impl FileLock {
    /// Espera até a trava do índice estar livre, criando a pasta se preciso.
    ///
    /// # Errors
    ///
    /// O erro do sistema quando a pasta ou o `.lock` não podem ser usados.
    pub(crate) fn acquire(index: &Path) -> io::Result<Self> {
        if let Some(parent) = index.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock_path(index))?;
        file.lock()?;
        Ok(Self { _file: file })
    }
}

fn lock_path(index: &Path) -> PathBuf {
    let mut name = OsString::from(index.as_os_str());
    name.push(".lock");
    PathBuf::from(name)
}

#[cfg(test)]
mod tests;
