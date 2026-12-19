//! Fake das miniaturas: guarda na memória, com a mesma recusa de ids.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, MutexGuard, PoisonError};

use daidalos_api::library::MapId;

use super::store::{ThumbnailStore, ThumbnailStoreError, checked_id};

/// Fake de teste do [`ThumbnailStore`].
///
/// # Examples
///
/// ```
/// use daidalos_api::library::MapId;
/// use daidalos_app::services::{InMemoryThumbnailStore, ThumbnailStore};
///
/// let store = InMemoryThumbnailStore::default();
/// assert_eq!(store.latest(&MapId::new("m-1"))?, None);
/// # Ok::<(), daidalos_app::services::ThumbnailStoreError>(())
/// ```
#[derive(Debug, Default)]
pub struct InMemoryThumbnailStore {
    thumbnails: Mutex<HashMap<String, (u64, Vec<u8>)>>,
}

impl InMemoryThumbnailStore {
    fn thumbnails(&self) -> MutexGuard<'_, HashMap<String, (u64, Vec<u8>)>> {
        self.thumbnails
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl ThumbnailStore for InMemoryThumbnailStore {
    fn latest(&self, map: &MapId) -> Result<Option<(u64, Vec<u8>)>, ThumbnailStoreError> {
        let id = checked_id(map)?;
        Ok(self.thumbnails().get(id).cloned())
    }

    fn save(&self, map: &MapId, doc_version: u64, png: &[u8]) -> Result<(), ThumbnailStoreError> {
        let id = checked_id(map)?.to_owned();
        self.thumbnails().insert(id, (doc_version, png.to_vec()));
        Ok(())
    }

    fn keep_only(&self, maps: &[MapId]) -> Result<(), ThumbnailStoreError> {
        let kept: HashSet<&str> = maps.iter().map(checked_id).collect::<Result<_, _>>()?;
        self.thumbnails().retain(|id, _| kept.contains(id.as_str()));
        Ok(())
    }
}
