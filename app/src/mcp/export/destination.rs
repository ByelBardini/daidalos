//! O nome do arquivo novo: "Mapa.png", "Mapa (2).png"... O arquivo vazio é
//! criado na hora, para duas exportações ao mesmo tempo não pegarem o mesmo.

use std::fs::OpenOptions;
use std::io;
use std::path::{Path, PathBuf};

const LAST_COPY: u32 = 9_999;

/// Um nome reservado; descartado sem [`Reserved::keep`], o arquivo some.
pub(super) struct Reserved {
    path: PathBuf,
    kept: bool,
}

impl Reserved {
    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    pub(super) fn keep(mut self) -> PathBuf {
        self.kept = true;
        std::mem::take(&mut self.path)
    }
}

impl Drop for Reserved {
    fn drop(&mut self) {
        if self.kept {
            return;
        }
        if let Err(error) = std::fs::remove_file(&self.path) {
            tracing::warn!(%error, path = %self.path.display(), "empty export left behind");
        }
    }
}

/// Cria `folder`, se preciso, e nele o primeiro nome livre.
pub(super) fn reserve(folder: &Path, stem: &str, extension: &str) -> io::Result<Reserved> {
    std::fs::create_dir_all(folder)?;
    for copy in 1..=LAST_COPY {
        let name = match copy {
            1 => format!("{stem}.{extension}"),
            _ => format!("{stem} ({copy}).{extension}"),
        };
        let path = folder.join(name);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_) => return Ok(Reserved { path, kept: false }),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        format!("{stem}.{extension} already has {LAST_COPY} copies, expected fewer"),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::test_support::TempFolder;

    #[test]
    fn each_reservation_takes_the_next_free_name() {
        let folder = TempFolder::new();
        let target = folder.path().join("novo");
        let first = reserve(&target, "Cripta", "png").unwrap().keep();
        let second = reserve(&target, "Cripta", "png").unwrap().keep();
        assert_eq!(first, target.join("Cripta.png"));
        assert_eq!(second, target.join("Cripta (2).png"));
    }

    #[test]
    fn a_dropped_reservation_leaves_nothing() {
        let folder = TempFolder::new();
        let path = {
            let reserved = reserve(folder.path(), "Cripta", "png").unwrap();
            reserved.path().to_path_buf()
        };
        assert!(!path.exists());
    }
}
