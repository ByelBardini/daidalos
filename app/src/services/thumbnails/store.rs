//! A porta do cache de miniaturas e o que ela recusa.

use daidalos_api::library::MapId;

/// O cache recusou a operação.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::ThumbnailStoreError;
///
/// let error = ThumbnailStoreError::InvalidMapId { id: "..".to_owned() };
/// assert!(error.to_string().ends_with("got \"..\""));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ThumbnailStoreError {
    /// O id não serve de nome de arquivo.
    #[error("map id must be non-empty and only contain [A-Za-z0-9-], got {id:?}")]
    InvalidMapId {
        /// O id recusado.
        id: String,
    },
    /// A pasta ou um arquivo do cache não pôde ser usado.
    #[error("thumbnail cache at {path} must be readable and writable, failed: {reason}")]
    Storage {
        /// Caminho que falhou.
        path: String,
        /// Motivo devolvido pelo sistema.
        reason: String,
    },
}

/// Porta do cache de miniaturas. `Send + Sync`: o gerador grava fora da tela.
///
/// # Examples
///
/// ```
/// use daidalos_api::library::MapId;
/// use daidalos_app::services::{InMemoryThumbnailStore, ThumbnailStore};
///
/// let store = InMemoryThumbnailStore::default();
/// let id = MapId::new("m-1");
/// store.save(&id, 3, b"png")?;
/// assert_eq!(store.latest(&id)?, Some((3, b"png".to_vec())));
/// store.keep_only(&[])?;
/// assert_eq!(store.latest(&id)?, None);
/// # Ok::<(), daidalos_app::services::ThumbnailStoreError>(())
/// ```
pub trait ThumbnailStore: Send + Sync {
    /// A versão e os bytes da miniatura guardada; `Ok(None)` quando não há.
    ///
    /// # Errors
    ///
    /// [`ThumbnailStoreError`] quando o id é recusado ou a leitura falha.
    fn latest(&self, map: &MapId) -> Result<Option<(u64, Vec<u8>)>, ThumbnailStoreError>;

    /// Guarda a miniatura da versão `doc_version` no lugar das outras do mapa.
    ///
    /// # Errors
    ///
    /// [`ThumbnailStoreError`] quando o id é recusado ou a gravação falha.
    fn save(&self, map: &MapId, doc_version: u64, png: &[u8]) -> Result<(), ThumbnailStoreError>;

    /// Apaga as miniaturas dos mapas fora de `maps`.
    ///
    /// # Errors
    ///
    /// [`ThumbnailStoreError`] quando um id é recusado (nada é apagado) ou a
    /// pasta não pode ser lida ou alterada.
    fn keep_only(&self, maps: &[MapId]) -> Result<(), ThumbnailStoreError>;
}

/// O id como parte de um nome de arquivo: sem separador, `.` nem `..`.
pub(super) fn checked_id(map: &MapId) -> Result<&str, ThumbnailStoreError> {
    let id = map.as_str();
    if is_safe_id(id) {
        return Ok(id);
    }
    Err(ThumbnailStoreError::InvalidMapId { id: id.to_owned() })
}

fn is_safe_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}
