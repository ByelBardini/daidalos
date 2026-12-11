//! Pasta temporária dos testes da release, apagada no fim.

use std::fs;
use std::path::PathBuf;

pub(crate) struct ScratchDir(PathBuf);

impl ScratchDir {
    /// `name` é único por teste: os testes rodam em paralelo.
    pub(crate) fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("xtask-release-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    pub(crate) fn file(&self, name: &str, content: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, content).unwrap();
        path
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
