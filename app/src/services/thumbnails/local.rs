//! Miniaturas em arquivos: `<pasta>/<id>-<versão>.png`. Arquivo com outro
//! nome não é do cache: não é lido nem apagado.

use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use daidalos_api::library::MapId;

use super::store::{ThumbnailStore, ThumbnailStoreError, checked_id};

/// Cache em arquivos: `<dados>/daidalos/thumbnails/`.
///
/// # Examples
///
/// ```no_run
/// use daidalos_app::services::LocalThumbnailStore;
///
/// let store = LocalThumbnailStore::in_data_dir()?;
/// # Ok::<(), daidalos_app::services::ThumbnailStoreError>(())
/// ```
#[derive(Debug, Clone)]
pub struct LocalThumbnailStore {
    root: PathBuf,
}

struct StoredThumbnail {
    path: PathBuf,
    map_id: String,
    doc_version: u64,
}

impl LocalThumbnailStore {
    /// Cache numa pasta qualquer (usado pelos testes).
    #[must_use]
    pub fn at(root: PathBuf) -> Self {
        Self { root }
    }

    /// Cache na pasta de dados do usuário.
    ///
    /// # Errors
    ///
    /// [`ThumbnailStoreError::Storage`] quando o sistema não informa a pasta.
    pub fn in_data_dir() -> Result<Self, ThumbnailStoreError> {
        let base = crate::services::data_base().ok_or_else(|| ThumbnailStoreError::Storage {
            path: "<data dir>".to_owned(),
            reason: "the operating system has no user data directory".to_owned(),
        })?;
        Ok(Self::at(
            base.join(crate::services::APP_FOLDER).join("thumbnails"),
        ))
    }

    /// As miniaturas na pasta; sem pasta, nenhuma.
    fn stored(&self) -> Result<Vec<StoredThumbnail>, ThumbnailStoreError> {
        let entries = match std::fs::read_dir(&self.root) {
            Ok(entries) => entries,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(storage_error(&self.root, &error)),
        };
        let mut stored = Vec::new();
        for entry in entries {
            let path = entry
                .map_err(|error| storage_error(&self.root, &error))?
                .path();
            stored.extend(parsed(path));
        }
        Ok(stored)
    }

    /// Grava ao lado e renomeia: uma queda no meio não deixa imagem pela metade.
    fn write(&self, name: &str, png: &[u8]) -> Result<PathBuf, ThumbnailStoreError> {
        std::fs::create_dir_all(&self.root).map_err(|error| storage_error(&self.root, &error))?;
        let target = self.root.join(name);
        let part = self.root.join(format!("{name}.part"));
        std::fs::write(&part, png).map_err(|error| storage_error(&part, &error))?;
        std::fs::rename(&part, &target).map_err(|error| storage_error(&target, &error))?;
        Ok(target)
    }
}

impl ThumbnailStore for LocalThumbnailStore {
    fn latest(&self, map: &MapId) -> Result<Option<(u64, Vec<u8>)>, ThumbnailStoreError> {
        let id = checked_id(map)?;
        let newest = self
            .stored()?
            .into_iter()
            .filter(|thumbnail| thumbnail.map_id == id)
            .max_by_key(|thumbnail| thumbnail.doc_version);
        let Some(thumbnail) = newest else {
            return Ok(None);
        };
        match std::fs::read(&thumbnail.path) {
            Ok(png) => Ok(Some((thumbnail.doc_version, png))),
            // Uma versão nova pode ter apagado esta entre a lista e a leitura.
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(storage_error(&thumbnail.path, &error)),
        }
    }

    fn save(&self, map: &MapId, doc_version: u64, png: &[u8]) -> Result<(), ThumbnailStoreError> {
        let id = checked_id(map)?;
        let target = self.write(&format!("{id}-{doc_version}.png"), png)?;
        for old in self.stored()? {
            if old.map_id == id && old.path != target {
                remove(&old.path)?;
            }
        }
        Ok(())
    }

    fn keep_only(&self, maps: &[MapId]) -> Result<(), ThumbnailStoreError> {
        let kept: HashSet<&str> = maps.iter().map(checked_id).collect::<Result<_, _>>()?;
        for thumbnail in self.stored()? {
            if !kept.contains(thumbnail.map_id.as_str()) {
                remove(&thumbnail.path)?;
            }
        }
        Ok(())
    }
}

fn parsed(path: PathBuf) -> Option<StoredThumbnail> {
    let stem = path.file_name()?.to_str()?.strip_suffix(".png")?;
    let (map_id, version) = stem.rsplit_once('-')?;
    // `parse` aceitaria o sinal de `+9`.
    if !version.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some(StoredThumbnail {
        map_id: map_id.to_owned(),
        doc_version: version.parse().ok()?,
        path,
    })
}

fn remove(path: &Path) -> Result<(), ThumbnailStoreError> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(storage_error(path, &error)),
        _ => Ok(()),
    }
}

fn storage_error(path: &Path, error: &std::io::Error) -> ThumbnailStoreError {
    ThumbnailStoreError::Storage {
        path: path.display().to_string(),
        reason: error.to_string(),
    }
}
