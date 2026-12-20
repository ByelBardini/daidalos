//! Cache local das texturas importadas, por hash do conteúdo. O único lugar do
//! app que importa `dirs` e grava arquivo de textura.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use daidalos_core::document::ContentHash;
use daidalos_core::texture::{TextureImage, TextureImageError, check_texture_image};

/// O cache recusou a operação.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum TextureStoreError {
    /// A imagem não passou na validação do core.
    #[error(transparent)]
    Image(#[from] TextureImageError),
    /// A pasta ou o arquivo do cache não pôde ser usado.
    #[error("texture cache at {path} must be readable and writable, failed: {reason}")]
    Storage {
        /// Caminho que falhou.
        path: String,
        /// Motivo devolvido pelo sistema.
        reason: String,
    },
}

/// Porta do cache local de texturas.
pub trait TextureStore {
    /// Valida os bytes pelo core e grava sob o hash; importar o mesmo conteúdo
    /// de novo não duplica.
    ///
    /// # Errors
    ///
    /// [`TextureStoreError`] quando a imagem é recusada ou a gravação falha.
    fn import(&self, bytes: &[u8]) -> Result<TextureImage, TextureStoreError>;

    /// Os bytes guardados sob o hash; `Ok(None)` quando não existe (a textura
    /// ausente, que o viewport trata com a cor de reserva).
    ///
    /// # Errors
    ///
    /// [`TextureStoreError::Storage`] quando a leitura falha por outro motivo.
    fn load(&self, hash: &ContentHash) -> Result<Option<Vec<u8>>, TextureStoreError>;
}

/// Cache em arquivos: `<dados>/daidalos/textures/<hash>`.
#[derive(Debug, Clone)]
pub struct LocalTextureStore {
    root: PathBuf,
}

impl LocalTextureStore {
    /// Cache numa pasta qualquer (usado pelos testes).
    #[must_use]
    pub fn at(root: PathBuf) -> Self {
        Self { root }
    }

    /// Cache na pasta de dados do usuário.
    ///
    /// # Errors
    ///
    /// [`TextureStoreError::Storage`] quando o sistema não informa a pasta.
    pub fn in_data_dir() -> Result<Self, TextureStoreError> {
        let base = crate::services::data_base().ok_or_else(|| TextureStoreError::Storage {
            path: "<data dir>".to_owned(),
            reason: "the operating system has no user data directory".to_owned(),
        })?;
        Ok(Self::at(
            base.join(crate::services::APP_FOLDER).join("textures"),
        ))
    }

    fn storage_error(path: &std::path::Path, error: &std::io::Error) -> TextureStoreError {
        TextureStoreError::Storage {
            path: path.display().to_string(),
            reason: error.to_string(),
        }
    }
}

impl TextureStore for LocalTextureStore {
    fn import(&self, bytes: &[u8]) -> Result<TextureImage, TextureStoreError> {
        let image = check_texture_image(bytes)?;
        std::fs::create_dir_all(&self.root)
            .map_err(|error| Self::storage_error(&self.root, &error))?;
        let target = self.root.join(image.hash.as_str());
        if !target.exists() {
            std::fs::write(&target, bytes).map_err(|error| Self::storage_error(&target, &error))?;
        }
        Ok(image)
    }

    fn load(&self, hash: &ContentHash) -> Result<Option<Vec<u8>>, TextureStoreError> {
        let target = self.root.join(hash.as_str());
        match std::fs::read(&target) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(Self::storage_error(&target, &error)),
        }
    }
}

/// Fake de teste: guarda na memória, com a mesma validação do core.
#[derive(Debug, Default)]
pub struct InMemoryTextureStore {
    files: Mutex<HashMap<String, Vec<u8>>>,
}

impl InMemoryTextureStore {
    /// Quantas texturas distintas estão guardadas.
    #[must_use]
    pub fn len(&self) -> usize {
        self.files().len()
    }

    /// Se não há nenhuma textura guardada.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn files(&self) -> std::sync::MutexGuard<'_, HashMap<String, Vec<u8>>> {
        self.files
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl TextureStore for InMemoryTextureStore {
    fn import(&self, bytes: &[u8]) -> Result<TextureImage, TextureStoreError> {
        let image = check_texture_image(bytes)?;
        self.files()
            .entry(image.hash.as_str().to_owned())
            .or_insert_with(|| bytes.to_vec());
        Ok(image)
    }

    fn load(&self, hash: &ContentHash) -> Result<Option<Vec<u8>>, TextureStoreError> {
        Ok(self.files().get(hash.as_str()).cloned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::textures::TexturePack;

    fn pack_bytes() -> &'static [u8] {
        TexturePack::all()[0].bytes
    }

    fn temp_root(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("daidalos-store-test-{name}-{}", std::process::id()))
    }

    #[test]
    fn in_memory_import_returns_image_and_load_returns_bytes() {
        let store = InMemoryTextureStore::default();
        let image = store.import(pack_bytes()).expect("pack png is valid");
        assert_eq!(store.load(&image.hash), Ok(Some(pack_bytes().to_vec())));
    }

    #[test]
    fn in_memory_import_twice_does_not_duplicate() {
        let store = InMemoryTextureStore::default();
        store.import(pack_bytes()).expect("valid");
        store.import(pack_bytes()).expect("valid");
        assert_eq!(store.len(), 1);
    }

    #[test]
    fn in_memory_load_of_unknown_hash_is_none() {
        let store = InMemoryTextureStore::default();
        let hash = ContentHash::from_hex(&"ab".repeat(32)).expect("64 hex digits");
        assert_eq!(store.load(&hash), Ok(None));
    }

    #[test]
    fn import_of_five_megabytes_cites_the_size() {
        let big = vec![0_u8; 5 * 1024 * 1024];
        let error = InMemoryTextureStore::default()
            .import(&big)
            .expect_err("over the 4 MiB limit");
        assert!(
            error.to_string().contains(&big.len().to_string()),
            "{error}"
        );
    }

    #[test]
    fn local_store_roundtrip_and_no_duplicate() {
        let root = temp_root("roundtrip");
        let store = LocalTextureStore::at(root.clone());
        let image = store.import(pack_bytes()).expect("valid");
        store.import(pack_bytes()).expect("valid again");
        let count = std::fs::read_dir(&root).expect("root exists").count();
        assert_eq!(count, 1);
        assert_eq!(store.load(&image.hash), Ok(Some(pack_bytes().to_vec())));
        std::fs::remove_dir_all(&root).expect("cleanup");
    }

    #[test]
    fn local_store_load_of_missing_file_is_none() {
        let store = LocalTextureStore::at(temp_root("missing"));
        let hash = ContentHash::from_hex(&"cd".repeat(32)).expect("64 hex digits");
        assert_eq!(store.load(&hash), Ok(None));
    }

    #[test]
    fn local_store_unavailable_directory_cites_the_path() {
        let blocker = temp_root("blocker");
        std::fs::write(&blocker, b"file, not dir").expect("temp writable");
        let store = LocalTextureStore::at(blocker.join("inside"));
        let error = store.import(pack_bytes()).expect_err("parent is a file");
        std::fs::remove_file(&blocker).expect("cleanup");
        assert!(
            error.to_string().contains("daidalos-store-test-blocker"),
            "{error}"
        );
    }
}
