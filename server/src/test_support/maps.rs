//! Os mapas em memória, com as pastas e as tags que as regras do repositório conferem.

use std::cmp::Reverse;
use std::sync::{Mutex, PoisonError};

use daidalos_api::maps::MapSort;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::modules::maps::{ListFilter, MapRepository, MapRepositoryFuture, MapTag, StoredMap};

/// Um mapa guardado pelo [`InMemoryMapRepository`], com a marca da lixeira.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StoredMapRow {
    pub(crate) map: StoredMap,
    pub(crate) deleted_at: Option<OffsetDateTime>,
}

/// Mapas, pastas (`owner`, `id`, viva) e tags (`owner`, tag) em `Vec`s, com a
/// mesma regra do Postgres: dono, `deleted_at` e pasta viva no gravar e no mover.
#[derive(Default)]
pub(crate) struct InMemoryMapRepository {
    maps: Mutex<Vec<StoredMapRow>>,
    folders: Mutex<Vec<(Uuid, Uuid, bool)>>,
    tags: Mutex<Vec<(Uuid, MapTag)>>,
}

impl InMemoryMapRepository {
    pub(crate) fn add_folder(&self, owner_id: Uuid, folder: Uuid, live: bool) {
        let mut folders = self.folders.lock().unwrap_or_else(PoisonError::into_inner);
        folders.push((owner_id, folder, live));
    }

    pub(crate) fn add_tag(&self, owner_id: Uuid, tag: MapTag) {
        let mut tags = self.tags.lock().unwrap_or_else(PoisonError::into_inner);
        tags.push((owner_id, tag));
    }

    /// Grava o mapa como está, sem conferir pasta nem tags.
    pub(crate) fn seed(&self, map: StoredMap) {
        let mut maps = self.maps.lock().unwrap_or_else(PoisonError::into_inner);
        maps.push(StoredMapRow {
            map,
            deleted_at: None,
        });
    }

    pub(crate) fn stored(&self) -> Vec<StoredMapRow> {
        self.maps
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn folder_live_now(&self, owner_id: Uuid, folder: Option<Uuid>) -> bool {
        let Some(folder) = folder else {
            return true;
        };
        let folders = self.folders.lock().unwrap_or_else(PoisonError::into_inner);
        folders.contains(&(owner_id, folder, true))
    }

    fn tag_exists_now(&self, owner_id: Uuid, tag: Uuid) -> bool {
        let tags = self.tags.lock().unwrap_or_else(PoisonError::into_inner);
        tags.iter()
            .any(|(owner, stored)| *owner == owner_id && stored.id == tag)
    }

    fn live_of(&self, owner_id: Uuid) -> Vec<StoredMap> {
        let maps = self.maps.lock().unwrap_or_else(PoisonError::into_inner);
        maps.iter()
            .filter(|row| row.map.owner_id == owner_id && row.deleted_at.is_none())
            .map(|row| row.map.clone())
            .collect()
    }

    fn list_now(&self, owner_id: Uuid, filter: &ListFilter, sort: MapSort) -> Vec<StoredMap> {
        let mut listed: Vec<StoredMap> = self
            .live_of(owner_id)
            .into_iter()
            .filter(|map| matches_filter(map, filter))
            .collect();
        match sort {
            MapSort::Edited => listed.sort_by_key(|map| (Reverse(map.updated_at), map.id)),
            MapSort::Name => {
                listed.sort_by_key(|map| (map.document.name().as_str().to_lowercase(), map.id));
            }
            MapSort::Created => listed.sort_by_key(|map| (Reverse(map.created_at), map.id)),
        }
        listed
    }

    fn insert_now(&self, map: &StoredMap) -> bool {
        if !self.folder_live_now(map.owner_id, map.folder_id) {
            return false;
        }
        let mut kept = map.clone();
        kept.tags
            .retain(|tag| self.tag_exists_now(map.owner_id, tag.id));
        self.seed(kept);
        true
    }

    fn update_live(
        &self,
        owner_id: Uuid,
        id: Uuid,
        change: impl FnOnce(&mut StoredMapRow),
    ) -> bool {
        let mut maps = self.maps.lock().unwrap_or_else(PoisonError::into_inner);
        let found = maps.iter_mut().find(|row| {
            row.map.id == id && row.map.owner_id == owner_id && row.deleted_at.is_none()
        });
        found.map(change).is_some()
    }

    fn rename_now(&self, renamed: &StoredMap, expected: u64) -> bool {
        let mut maps = self.maps.lock().unwrap_or_else(PoisonError::into_inner);
        let found = maps.iter_mut().find(|row| {
            row.map.id == renamed.id
                && row.map.owner_id == renamed.owner_id
                && row.deleted_at.is_none()
                && row.map.doc_version == expected
        });
        found.map(|row| row.map = renamed.clone()).is_some()
    }

    fn move_now(&self, moved: &StoredMap) -> bool {
        if !self.folder_live_now(moved.owner_id, moved.folder_id) {
            return false;
        }
        self.update_live(moved.owner_id, moved.id, |row| {
            row.map.folder_id = moved.folder_id;
            row.map.updated_at = moved.updated_at;
        })
    }
}

fn matches_filter(map: &StoredMap, filter: &ListFilter) -> bool {
    match filter {
        ListFilter::Root => map.folder_id.is_none(),
        ListFilter::Folder(folder) => map.folder_id == Some(*folder),
        ListFilter::Tag(tag) => map.tags.iter().any(|stored| stored.id == *tag),
        ListFilter::Search(text) => {
            let wanted = text.as_str().to_lowercase();
            let has = |name: &str| name.to_lowercase().contains(&wanted);
            has(map.document.name().as_str()) || map.tags.iter().any(|tag| has(tag.name.as_str()))
        }
    }
}

impl MapRepository for InMemoryMapRepository {
    fn folder_is_live(&self, owner_id: Uuid, folder: Uuid) -> MapRepositoryFuture<'_, bool> {
        let live = self.folder_live_now(owner_id, Some(folder));
        Box::pin(async move { Ok(live) })
    }

    fn tag_exists(&self, owner_id: Uuid, tag: Uuid) -> MapRepositoryFuture<'_, bool> {
        let exists = self.tag_exists_now(owner_id, tag);
        Box::pin(async move { Ok(exists) })
    }

    fn list<'a>(
        &'a self,
        owner_id: Uuid,
        filter: &'a ListFilter,
        sort: MapSort,
    ) -> MapRepositoryFuture<'a, Vec<StoredMap>> {
        let listed = self.list_now(owner_id, filter, sort);
        Box::pin(async move { Ok(listed) })
    }

    fn find_live(&self, owner_id: Uuid, id: Uuid) -> MapRepositoryFuture<'_, Option<StoredMap>> {
        let found = self.live_of(owner_id).into_iter().find(|map| map.id == id);
        Box::pin(async move { Ok(found) })
    }

    fn insert<'a>(&'a self, map: &'a StoredMap) -> MapRepositoryFuture<'a, bool> {
        let inserted = self.insert_now(map);
        Box::pin(async move { Ok(inserted) })
    }

    fn save_rename<'a>(
        &'a self,
        map: &'a StoredMap,
        expected: u64,
    ) -> MapRepositoryFuture<'a, bool> {
        let saved = self.rename_now(map, expected);
        Box::pin(async move { Ok(saved) })
    }

    fn move_to<'a>(&'a self, moved: &'a StoredMap) -> MapRepositoryFuture<'a, bool> {
        let moved = self.move_now(moved);
        Box::pin(async move { Ok(moved) })
    }

    fn trash(&self, owner_id: Uuid, id: Uuid, at: OffsetDateTime) -> MapRepositoryFuture<'_, bool> {
        let trashed = self.update_live(owner_id, id, |row| row.deleted_at = Some(at));
        Box::pin(async move { Ok(trashed) })
    }
}
