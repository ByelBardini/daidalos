//! As tags do usuário em `<dados>/daidalos/objects/tags.json`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use daidalos_core::document::ObjectRef;
use daidalos_core::library::{MAX_TAGS_PER_MAP, TagName};
use serde::{Deserialize, Serialize};

use super::AssetTags;

use crate::services::file_lock::FileLock;

const TAGS_FILE: &str = "tags.json";

/// O arquivo das tags recusou a operação.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::AssetTagStoreError;
///
/// let error = AssetTagStoreError::TooManyTags { count: 21 };
/// assert!(error.to_string().contains("21"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AssetTagStoreError {
    /// Mais tags do que um objeto aceita, já unidas as repetidas.
    #[error("asset tags must be at most {MAX_TAGS_PER_MAP} per object, got {count}")]
    TooManyTags {
        /// Quantas sobraram.
        count: usize,
    },
    /// O arquivo existe mas não pôde ser lido como a lista de tags.
    #[error("asset tags at {path} must be a JSON list of tagged objects, failed: {reason}")]
    CorruptFile {
        /// Caminho do arquivo.
        path: String,
        /// Motivo dado pelo leitor.
        reason: String,
    },
    /// A pasta ou o arquivo não pôde ser usado.
    #[error("asset tags at {path} must be readable and writable, failed: {reason}")]
    Storage {
        /// Caminho que falhou.
        path: String,
        /// Motivo devolvido pelo sistema.
        reason: String,
    },
}

/// Porta das tags que o usuário deu aos objetos.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{AssetTagStore, AssetTags, InMemoryAssetTagStore};
///
/// let store: Box<dyn AssetTagStore> = Box::new(InMemoryAssetTagStore::default());
/// assert_eq!(store.all()?, AssetTags::default());
/// # Ok::<(), daidalos_app::services::AssetTagStoreError>(())
/// ```
pub trait AssetTagStore: Send + Sync {
    /// Tudo o que o usuário gravou.
    ///
    /// # Errors
    ///
    /// [`AssetTagStoreError`] quando o arquivo não pode ser lido.
    fn all(&self) -> Result<AssetTags, AssetTagStoreError>;

    /// Troca as tags do objeto; lista vazia esconde as do kit. Repetidas (sem
    /// caixa) viram a primeira grafia.
    ///
    /// # Errors
    ///
    /// [`AssetTagStoreError::TooManyTags`] acima de [`MAX_TAGS_PER_MAP`], e as
    /// do arquivo; arquivo corrompido não é sobrescrito.
    fn set(&self, asset: &ObjectRef, tags: Vec<TagName>) -> Result<(), AssetTagStoreError>;
}

/// Tags em arquivo: `<raiz>/tags.json`.
///
/// # Examples
///
/// ```no_run
/// use daidalos_app::services::{AssetTagStore, LocalAssetTagStore};
///
/// let tags = LocalAssetTagStore::in_data_dir()?.all()?;
/// # Ok::<(), daidalos_app::services::AssetTagStoreError>(())
/// ```
#[derive(Debug)]
pub struct LocalAssetTagStore {
    root: PathBuf,
}

/// Fake de teste: guarda na memória, com as mesmas regras de tag.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{AssetTagStore, InMemoryAssetTagStore};
///
/// assert!(InMemoryAssetTagStore::default().all().is_ok());
/// ```
#[derive(Debug, Default)]
pub struct InMemoryAssetTagStore {
    tags: Mutex<AssetTags>,
}

/// Uma linha do arquivo.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TaggedAsset {
    asset: ObjectRef,
    tags: Vec<TagName>,
}

impl LocalAssetTagStore {
    /// Arquivo numa pasta qualquer (usado pelos testes).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::LocalAssetTagStore;
    ///
    /// let store = LocalAssetTagStore::at(std::env::temp_dir().join("daidalos-tags"));
    /// ```
    #[must_use]
    pub fn at(root: PathBuf) -> Self {
        Self { root }
    }

    /// Arquivo na pasta de dados do usuário.
    ///
    /// # Errors
    ///
    /// [`AssetTagStoreError::Storage`] quando o sistema não informa a pasta.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use daidalos_app::services::LocalAssetTagStore;
    ///
    /// let store = LocalAssetTagStore::in_data_dir()?;
    /// # Ok::<(), daidalos_app::services::AssetTagStoreError>(())
    /// ```
    pub fn in_data_dir() -> Result<Self, AssetTagStoreError> {
        let base = crate::services::data_base().ok_or_else(|| AssetTagStoreError::Storage {
            path: "<data dir>".to_owned(),
            reason: "the operating system has no user data directory".to_owned(),
        })?;
        Ok(Self::at(
            base.join(crate::services::APP_FOLDER).join("objects"),
        ))
    }

    fn file_path(&self) -> PathBuf {
        self.root.join(TAGS_FILE)
    }

    /// Vale entre processos: a janela e o `--mcp` gravam o mesmo arquivo.
    fn lock(&self) -> Result<FileLock, AssetTagStoreError> {
        let path = self.file_path();
        FileLock::acquire(&path).map_err(|error| storage_error(&path, &error))
    }

    /// Grava ao lado e renomeia: uma queda no meio não deixa o arquivo pela metade.
    fn write_file(&self, tags: &AssetTags) -> Result<(), AssetTagStoreError> {
        std::fs::create_dir_all(&self.root).map_err(|error| storage_error(&self.root, &error))?;
        let target = self.file_path();
        let draft = target.with_extension("json.tmp");
        let entries: Vec<TaggedAsset> = tags
            .entries()
            .map(|(asset, tags)| TaggedAsset {
                asset: asset.clone(),
                tags: tags.clone(),
            })
            .collect();
        let json =
            serde_json::to_vec_pretty(&entries).map_err(|error| corrupt_file(&target, &error))?;
        std::fs::write(&draft, json).map_err(|error| storage_error(&draft, &error))?;
        std::fs::rename(&draft, &target).map_err(|error| storage_error(&target, &error))
    }
}

impl AssetTagStore for LocalAssetTagStore {
    fn all(&self) -> Result<AssetTags, AssetTagStoreError> {
        let path = self.file_path();
        let json = match std::fs::read(&path) {
            Ok(json) => json,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(AssetTags::default());
            }
            Err(error) => return Err(storage_error(&path, &error)),
        };
        let entries: Vec<TaggedAsset> =
            serde_json::from_slice(&json).map_err(|error| corrupt_file(&path, &error))?;
        let mut tags = AssetTags::default();
        for entry in entries {
            tags.put(entry.asset, entry.tags);
        }
        Ok(tags)
    }

    fn set(&self, asset: &ObjectRef, tags: Vec<TagName>) -> Result<(), AssetTagStoreError> {
        let tags = accepted(tags)?;
        let _writing = self.lock()?;
        let mut all = self.all()?;
        all.put(asset.clone(), tags);
        self.write_file(&all)
    }
}

impl AssetTagStore for InMemoryAssetTagStore {
    fn all(&self) -> Result<AssetTags, AssetTagStoreError> {
        Ok(locked(&self.tags).clone())
    }

    fn set(&self, asset: &ObjectRef, tags: Vec<TagName>) -> Result<(), AssetTagStoreError> {
        let tags = accepted(tags)?;
        locked(&self.tags).put(asset.clone(), tags);
        Ok(())
    }
}

/// Repetidas (sem caixa) viram a primeira grafia, e só então o limite é contado.
fn accepted(mut tags: Vec<TagName>) -> Result<Vec<TagName>, AssetTagStoreError> {
    let mut seen = HashSet::new();
    tags.retain(|tag| seen.insert(tag.folded()));
    if tags.len() > MAX_TAGS_PER_MAP {
        let count = tags.len();
        return Err(AssetTagStoreError::TooManyTags { count });
    }
    Ok(tags)
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn storage_error(path: &Path, error: &std::io::Error) -> AssetTagStoreError {
    AssetTagStoreError::Storage {
        path: path.display().to_string(),
        reason: error.to_string(),
    }
}

fn corrupt_file(path: &Path, error: &serde_json::Error) -> AssetTagStoreError {
    AssetTagStoreError::CorruptFile {
        path: path.display().to_string(),
        reason: error.to_string(),
    }
}
