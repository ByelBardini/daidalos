//! Cache local dos objetos importados: a imagem em `<raiz>/<hash>` e o nome e o
//! tamanho em `<raiz>/index.json`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use daidalos_core::document::{ContentHash, ObjectError, ObjectSize};
use daidalos_core::texture::{TextureImage, TextureImageError, check_texture_image};
use serde::{Deserialize, Serialize};

use crate::services::file_lock::FileLock;

/// Menor largura de um objeto importado, em células.
pub const MIN_UPLOAD_WIDTH: f32 = 0.25;
/// Maior largura de um objeto importado, em células.
pub const MAX_UPLOAD_WIDTH: f32 = 20.0;
const INDEX_FILE: &str = "index.json";

/// Um objeto importado, como o painel o lista.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{InMemoryObjectStore, ObjectStore, ObjectPack};
///
/// let barrel = ObjectPack::find("barril").ok_or("in the pack")?;
/// let store = InMemoryObjectStore::default();
/// let object = store.import(barrel.bytes, "Meu barril", 2.0)?;
/// assert_eq!(object.size.height(), 2.0);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UploadedObject {
    /// Hash do arquivo, o que o documento grava.
    pub hash: ContentHash,
    /// Nome dado na importação, sem espaços nas pontas.
    pub name: String,
    /// Tamanho em células, na escala 1.
    pub size: ObjectSize,
}

/// O cache recusou a operação.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::ObjectStoreError;
///
/// let error = ObjectStoreError::WidthOutOfRange { value: 21.0 };
/// assert!(error.to_string().ends_with("got 21"));
/// ```
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ObjectStoreError {
    /// A imagem não passou na validação do core.
    #[error(transparent)]
    Image(#[from] TextureImageError),
    /// A altura calculada sai da faixa do documento.
    #[error(transparent)]
    Size(#[from] ObjectError),
    /// Nome em branco.
    #[error("object name must have at least one visible character, got {name:?}")]
    BlankName {
        /// O nome recusado.
        name: String,
    },
    /// Largura fora de [`MIN_UPLOAD_WIDTH`]..=[`MAX_UPLOAD_WIDTH`].
    #[error("object width must be {MIN_UPLOAD_WIDTH}..={MAX_UPLOAD_WIDTH} cells, got {value}")]
    WidthOutOfRange {
        /// A largura recusada.
        value: f32,
    },
    /// O índice existe mas não pôde ser lido como a lista de objetos.
    #[error("object index at {path} must be a JSON list of objects, failed: {reason}")]
    CorruptIndex {
        /// Caminho do índice.
        path: String,
        /// Motivo dado pelo leitor.
        reason: String,
    },
    /// A pasta ou um arquivo do cache não pôde ser usado.
    #[error("object cache at {path} must be readable and writable, failed: {reason}")]
    Storage {
        /// Caminho que falhou.
        path: String,
        /// Motivo devolvido pelo sistema.
        reason: String,
    },
}

/// Porta do cache local de objetos importados.
pub trait ObjectStore {
    /// Valida a imagem, o nome e a largura e guarda sob o hash; a altura sai da
    /// proporção da imagem. O mesmo conteúdo de novo atualiza nome e tamanho.
    ///
    /// # Errors
    ///
    /// [`ObjectStoreError`] quando um valor é recusado ou a gravação falha.
    fn import(
        &self,
        bytes: &[u8],
        name: &str,
        width_cells: f32,
    ) -> Result<UploadedObject, ObjectStoreError>;

    /// Valida a imagem e a guarda sob o hash sem listá-la: é como entra o objeto
    /// de um kit, que o índice dos kits é quem lista.
    ///
    /// # Errors
    ///
    /// [`ObjectStoreError`] quando a imagem é recusada ou a gravação falha.
    fn keep(&self, bytes: &[u8]) -> Result<TextureImage, ObjectStoreError>;

    /// Os objetos importados, na ordem da primeira importação.
    ///
    /// # Errors
    ///
    /// [`ObjectStoreError`] quando o índice não pode ser lido.
    fn list(&self) -> Result<Vec<UploadedObject>, ObjectStoreError>;

    /// Os bytes guardados sob o hash; `Ok(None)` quando não existe.
    ///
    /// # Errors
    ///
    /// [`ObjectStoreError::Storage`] quando a leitura falha por outro motivo.
    fn load(&self, hash: &ContentHash) -> Result<Option<Vec<u8>>, ObjectStoreError>;
}

/// Cache em arquivos: `<dados>/daidalos/objects/`.
#[derive(Debug, Clone)]
pub struct LocalObjectStore {
    root: PathBuf,
}

/// Fake de teste: guarda na memória, com a mesma validação.
#[derive(Debug, Default)]
pub struct InMemoryObjectStore {
    cache: Mutex<MemoryCache>,
}

#[derive(Debug, Default)]
struct MemoryCache {
    index: Vec<UploadedObject>,
    files: HashMap<ContentHash, Vec<u8>>,
}

impl LocalObjectStore {
    /// Cache numa pasta qualquer (usado pelos testes).
    #[must_use]
    pub fn at(root: PathBuf) -> Self {
        Self { root }
    }

    /// Cache na pasta de dados do usuário.
    ///
    /// # Errors
    ///
    /// [`ObjectStoreError::Storage`] quando o sistema não informa a pasta.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use daidalos_app::services::LocalObjectStore;
    ///
    /// let store = LocalObjectStore::in_data_dir()?;
    /// # Ok::<(), daidalos_app::services::ObjectStoreError>(())
    /// ```
    pub fn in_data_dir() -> Result<Self, ObjectStoreError> {
        let base = crate::services::data_base().ok_or_else(|| ObjectStoreError::Storage {
            path: "<data dir>".to_owned(),
            reason: "the operating system has no user data directory".to_owned(),
        })?;
        Ok(Self::at(
            base.join(crate::services::APP_FOLDER).join("objects"),
        ))
    }

    fn read_optional(path: &Path) -> Result<Option<Vec<u8>>, ObjectStoreError> {
        match std::fs::read(path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(storage_error(path, &error)),
        }
    }

    fn write_image(&self, hash: &ContentHash, bytes: &[u8]) -> Result<(), ObjectStoreError> {
        std::fs::create_dir_all(&self.root).map_err(|error| storage_error(&self.root, &error))?;
        let target = self.root.join(hash.as_str());
        if target.exists() {
            return Ok(());
        }
        std::fs::write(&target, bytes).map_err(|error| storage_error(&target, &error))
    }

    /// Vale entre processos: a janela e o `--mcp` gravam o mesmo índice.
    fn lock(&self) -> Result<FileLock, ObjectStoreError> {
        let path = self.root.join(INDEX_FILE);
        FileLock::acquire(&path).map_err(|error| storage_error(&path, &error))
    }

    /// Grava ao lado e renomeia: uma queda no meio não deixa o índice pela metade.
    fn write_index(&self, index: &[UploadedObject]) -> Result<(), ObjectStoreError> {
        let target = self.root.join(INDEX_FILE);
        let draft = target.with_extension("json.tmp");
        let json =
            serde_json::to_vec_pretty(index).map_err(|error| corrupt_index(&target, &error))?;
        std::fs::write(&draft, json).map_err(|error| storage_error(&draft, &error))?;
        std::fs::rename(&draft, &target).map_err(|error| storage_error(&target, &error))
    }
}

impl ObjectStore for LocalObjectStore {
    fn import(
        &self,
        bytes: &[u8],
        name: &str,
        width_cells: f32,
    ) -> Result<UploadedObject, ObjectStoreError> {
        let object = checked_upload(bytes, name, width_cells)?;
        let _writing = self.lock()?;
        // Antes de gravar qualquer coisa: índice corrompido não é sobrescrito.
        let mut index = self.list()?;
        self.write_image(&object.hash, bytes)?;
        upsert(&mut index, object.clone());
        self.write_index(&index)?;
        Ok(object)
    }

    fn keep(&self, bytes: &[u8]) -> Result<TextureImage, ObjectStoreError> {
        let image = check_texture_image(bytes)?;
        self.write_image(&image.hash, bytes)?;
        Ok(image)
    }

    fn list(&self) -> Result<Vec<UploadedObject>, ObjectStoreError> {
        let path = self.root.join(INDEX_FILE);
        let Some(json) = Self::read_optional(&path)? else {
            return Ok(Vec::new());
        };
        serde_json::from_slice(&json).map_err(|error| corrupt_index(&path, &error))
    }

    fn load(&self, hash: &ContentHash) -> Result<Option<Vec<u8>>, ObjectStoreError> {
        Self::read_optional(&self.root.join(hash.as_str()))
    }
}

impl InMemoryObjectStore {
    fn cache(&self) -> MutexGuard<'_, MemoryCache> {
        self.cache.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl ObjectStore for InMemoryObjectStore {
    fn import(
        &self,
        bytes: &[u8],
        name: &str,
        width_cells: f32,
    ) -> Result<UploadedObject, ObjectStoreError> {
        let object = checked_upload(bytes, name, width_cells)?;
        let mut cache = self.cache();
        cache.files.insert(object.hash.clone(), bytes.to_vec());
        upsert(&mut cache.index, object.clone());
        Ok(object)
    }

    fn keep(&self, bytes: &[u8]) -> Result<TextureImage, ObjectStoreError> {
        let image = check_texture_image(bytes)?;
        self.cache()
            .files
            .insert(image.hash.clone(), bytes.to_vec());
        Ok(image)
    }

    fn list(&self) -> Result<Vec<UploadedObject>, ObjectStoreError> {
        Ok(self.cache().index.clone())
    }

    fn load(&self, hash: &ContentHash) -> Result<Option<Vec<u8>>, ObjectStoreError> {
        Ok(self.cache().files.get(hash).cloned())
    }
}

fn checked_upload(
    bytes: &[u8],
    name: &str,
    width_cells: f32,
) -> Result<UploadedObject, ObjectStoreError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        let name = name.to_owned();
        return Err(ObjectStoreError::BlankName { name });
    }
    if !(MIN_UPLOAD_WIDTH..=MAX_UPLOAD_WIDTH).contains(&width_cells) {
        return Err(ObjectStoreError::WidthOutOfRange { value: width_cells });
    }
    let image = check_texture_image(bytes)?;
    Ok(UploadedObject {
        size: proportional_size(&image, width_cells)?,
        name: trimmed.to_owned(),
        hash: image.hash,
    })
}

fn proportional_size(image: &TextureImage, width: f32) -> Result<ObjectSize, ObjectStoreError> {
    // O core limita cada lado a 2048 px, então os dois cabem em `u16`.
    let pixels = |side: u32| f32::from(u16::try_from(side).unwrap_or(u16::MAX));
    let height = width * pixels(image.height) / pixels(image.width);
    Ok(ObjectSize::new(width, height)?)
}

fn upsert(index: &mut Vec<UploadedObject>, object: UploadedObject) {
    match index.iter_mut().find(|entry| entry.hash == object.hash) {
        Some(entry) => *entry = object,
        None => index.push(object),
    }
}

fn storage_error(path: &Path, error: &std::io::Error) -> ObjectStoreError {
    ObjectStoreError::Storage {
        path: path.display().to_string(),
        reason: error.to_string(),
    }
}

fn corrupt_index(path: &Path, error: &serde_json::Error) -> ObjectStoreError {
    ObjectStoreError::CorruptIndex {
        path: path.display().to_string(),
        reason: error.to_string(),
    }
}

#[cfg(test)]
mod tests;
