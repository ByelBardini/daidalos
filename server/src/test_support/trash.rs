//! A lixeira em memória: pastas e mapas com as marcas `deleted_at` e
//! `trash_root_id`, com a mesma regra do Postgres (dono, apagado direto, órfão na raiz).

use std::cmp::Reverse;
use std::sync::{Mutex, PoisonError};

use daidalos_api::maps::MapPreview;
use daidalos_api::trash::{TrashContents, TrashKind};
use daidalos_core::document::MapDocument;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::modules::trash::{
    ExpiredTrashItem, RestoreTarget, TrashEntry, TrashRepository, TrashRepositoryFuture,
    restore_target,
};

/// Uma pasta da lixeira em memória.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TrashFolderRow {
    pub(crate) id: Uuid,
    pub(crate) owner_id: Uuid,
    pub(crate) parent_id: Option<Uuid>,
    pub(crate) name: String,
    pub(crate) deleted_at: Option<OffsetDateTime>,
    pub(crate) trash_root_id: Option<Uuid>,
}

/// Um mapa da lixeira em memória; o nome é o do documento.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TrashMapRow {
    pub(crate) id: Uuid,
    pub(crate) owner_id: Uuid,
    pub(crate) folder_id: Option<Uuid>,
    pub(crate) document: MapDocument,
    pub(crate) deleted_at: Option<OffsetDateTime>,
    pub(crate) trash_root_id: Option<Uuid>,
}

/// Pastas e mapas em `Vec`s; só o apagado direto do dono é item.
#[derive(Default)]
pub(crate) struct InMemoryTrashRepository {
    folders: Mutex<Vec<TrashFolderRow>>,
    maps: Mutex<Vec<TrashMapRow>>,
}

impl InMemoryTrashRepository {
    pub(crate) fn add_folder(&self, row: TrashFolderRow) {
        self.folder_rows().push(row);
    }

    pub(crate) fn add_map(&self, row: TrashMapRow) {
        self.map_rows().push(row);
    }

    pub(crate) fn folders(&self) -> Vec<TrashFolderRow> {
        self.folder_rows().clone()
    }

    pub(crate) fn maps(&self) -> Vec<TrashMapRow> {
        self.map_rows().clone()
    }

    fn folder_rows(&self) -> std::sync::MutexGuard<'_, Vec<TrashFolderRow>> {
        self.folders.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn map_rows(&self) -> std::sync::MutexGuard<'_, Vec<TrashMapRow>> {
        self.maps.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn list_now(&self, owner_id: Uuid) -> Vec<TrashEntry> {
        let mut entries: Vec<TrashEntry> = self.folder_entries(owner_id);
        entries.extend(self.map_entries(owner_id));
        entries.sort_by_key(|entry| Reverse((entry.deleted_at, entry.id)));
        entries
    }

    fn origin_name(&self, origin: Option<Uuid>) -> Option<String> {
        let folders = self.folder_rows();
        let found = folders.iter().find(|row| Some(row.id) == origin);
        found.map(|row| row.name.clone())
    }

    fn folder_entries(&self, owner_id: Uuid) -> Vec<TrashEntry> {
        let roots: Vec<TrashFolderRow> = self
            .folders()
            .into_iter()
            .filter(|row| is_root(row.owner_id, row.deleted_at, row.trash_root_id, owner_id))
            .collect();
        roots
            .into_iter()
            .map(|row| TrashEntry {
                kind: TrashKind::Folder,
                id: row.id,
                origin: self.origin_name(row.parent_id),
                deleted_at: row.deleted_at.unwrap_or(OffsetDateTime::UNIX_EPOCH),
                preview: None,
                contents: Some(self.carried_by(row.id)),
                name: row.name,
            })
            .collect()
    }

    fn map_entries(&self, owner_id: Uuid) -> Vec<TrashEntry> {
        let roots: Vec<TrashMapRow> = self
            .maps()
            .into_iter()
            .filter(|row| is_root(row.owner_id, row.deleted_at, row.trash_root_id, owner_id))
            .collect();
        roots
            .into_iter()
            .map(|row| TrashEntry {
                kind: TrashKind::Map,
                id: row.id,
                name: row.document.name().as_str().to_owned(),
                origin: self.origin_name(row.folder_id),
                deleted_at: row.deleted_at.unwrap_or(OffsetDateTime::UNIX_EPOCH),
                preview: Some(MapPreview::of(&row.document)),
                contents: None,
            })
            .collect()
    }

    fn carried_by(&self, root: Uuid) -> TrashContents {
        let count = |found: usize| u32::try_from(found).unwrap_or(u32::MAX);
        let took = |trash_root_id: Option<Uuid>| trash_root_id == Some(root);
        let folders = self.folder_rows();
        let maps = self.map_rows();
        TrashContents {
            maps: count(maps.iter().filter(|row| took(row.trash_root_id)).count()),
            folders: count(folders.iter().filter(|row| took(row.trash_root_id)).count()),
        }
    }

    fn folder_is_live(&self, owner_id: Uuid, folder: Uuid) -> bool {
        let folders = self.folder_rows();
        folders
            .iter()
            .any(|row| row.id == folder && row.owner_id == owner_id && row.deleted_at.is_none())
    }

    /// A origem do item apagado direto do dono; `None` fora da lixeira.
    #[expect(
        clippy::option_option,
        reason = "fora da lixeira (None) é diferente de origem na raiz (Some(None)), como no Postgres"
    )]
    fn root_origin(&self, owner_id: Uuid, kind: TrashKind, id: Uuid) -> Option<Option<Uuid>> {
        match kind {
            TrashKind::Map => self.map_rows().iter().find_map(|row| {
                let found = row.id == id
                    && is_root(row.owner_id, row.deleted_at, row.trash_root_id, owner_id);
                found.then_some(row.folder_id)
            }),
            TrashKind::Folder => self.folder_rows().iter().find_map(|row| {
                let found = row.id == id
                    && is_root(row.owner_id, row.deleted_at, row.trash_root_id, owner_id);
                found.then_some(row.parent_id)
            }),
        }
    }

    fn restore_now(&self, owner_id: Uuid, kind: TrashKind, id: Uuid) -> Option<RestoreTarget> {
        let origin = self.root_origin(owner_id, kind, id)?;
        let live = origin.is_none_or(|folder| self.folder_is_live(owner_id, folder));
        let target = restore_target(origin, live);
        let to_root = target == RestoreTarget::Root;
        for row in self.map_rows().iter_mut() {
            if kind == TrashKind::Map && row.id == id {
                row.deleted_at = None;
                row.folder_id = row.folder_id.filter(|_| !to_root);
            }
            bring_back(&mut row.deleted_at, &mut row.trash_root_id, id);
        }
        for row in self.folder_rows().iter_mut() {
            if kind == TrashKind::Folder && row.id == id {
                row.deleted_at = None;
                row.parent_id = row.parent_id.filter(|_| !to_root);
            }
            bring_back(&mut row.deleted_at, &mut row.trash_root_id, id);
        }
        Some(target)
    }

    /// Apaga o item e o que ele levou; quem ainda apontava para uma pasta apagada fica na raiz.
    fn purge_now(&self, owner_id: Uuid, kind: TrashKind, id: Uuid) -> bool {
        if self.root_origin(owner_id, kind, id).is_none() {
            return false;
        }
        let carried = |row_id: Uuid, root: Option<Uuid>| row_id == id || root == Some(id);
        self.map_rows()
            .retain(|row| !carried(row.id, row.trash_root_id));
        let mut folders = self.folder_rows();
        let gone: Vec<Uuid> = folders
            .iter()
            .filter(|row| carried(row.id, row.trash_root_id))
            .map(|row| row.id)
            .collect();
        folders.retain(|row| !gone.contains(&row.id));
        for row in folders.iter_mut() {
            row.parent_id = row.parent_id.filter(|folder| !gone.contains(folder));
        }
        for row in self.map_rows().iter_mut() {
            row.folder_id = row.folder_id.filter(|folder| !gone.contains(folder));
        }
        true
    }

    fn empty_now(&self, owner_id: Uuid) {
        let roots: Vec<(TrashKind, Uuid)> = self
            .list_now(owner_id)
            .iter()
            .map(|entry| (entry.kind, entry.id))
            .collect();
        for (kind, id) in roots {
            self.purge_now(owner_id, kind, id);
        }
    }

    /// Os apagados direto até `cutoff`, de qualquer dono: mapas, depois pastas.
    fn expired_now(&self, cutoff: OffsetDateTime) -> Vec<ExpiredTrashItem> {
        let expired = |deleted_at: Option<OffsetDateTime>, root: Option<Uuid>| {
            root.is_none() && deleted_at.is_some_and(|at| at <= cutoff)
        };
        let item = |owner_id, kind, id| ExpiredTrashItem { owner_id, kind, id };
        let mut found: Vec<ExpiredTrashItem> = self
            .map_rows()
            .iter()
            .filter(|row| expired(row.deleted_at, row.trash_root_id))
            .map(|row| item(row.owner_id, TrashKind::Map, row.id))
            .collect();
        let folders = self.folder_rows();
        let folders = folders
            .iter()
            .filter(|row| expired(row.deleted_at, row.trash_root_id));
        found.extend(folders.map(|row| item(row.owner_id, TrashKind::Folder, row.id)));
        found
    }
}

/// A linha levada pela pasta `root` volta à vida, sem marca da lixeira.
fn bring_back(
    deleted_at: &mut Option<OffsetDateTime>,
    trash_root_id: &mut Option<Uuid>,
    root: Uuid,
) {
    if *trash_root_id == Some(root) {
        (*deleted_at, *trash_root_id) = (None, None);
    }
}

fn is_root(
    row_owner: Uuid,
    deleted_at: Option<OffsetDateTime>,
    trash_root_id: Option<Uuid>,
    owner_id: Uuid,
) -> bool {
    row_owner == owner_id && deleted_at.is_some() && trash_root_id.is_none()
}

impl TrashRepository for InMemoryTrashRepository {
    fn list(&self, owner_id: Uuid) -> TrashRepositoryFuture<'_, Vec<TrashEntry>> {
        let entries = self.list_now(owner_id);
        Box::pin(async move { Ok(entries) })
    }

    fn restore(
        &self,
        owner_id: Uuid,
        kind: TrashKind,
        id: Uuid,
    ) -> TrashRepositoryFuture<'_, Option<RestoreTarget>> {
        let restored = self.restore_now(owner_id, kind, id);
        Box::pin(async move { Ok(restored) })
    }

    fn purge(&self, owner_id: Uuid, kind: TrashKind, id: Uuid) -> TrashRepositoryFuture<'_, bool> {
        let purged = self.purge_now(owner_id, kind, id);
        Box::pin(async move { Ok(purged) })
    }

    fn empty(&self, owner_id: Uuid) -> TrashRepositoryFuture<'_, ()> {
        self.empty_now(owner_id);
        Box::pin(async { Ok(()) })
    }

    fn expired_roots(
        &self,
        cutoff: OffsetDateTime,
    ) -> TrashRepositoryFuture<'_, Vec<ExpiredTrashItem>> {
        let expired = self.expired_now(cutoff);
        Box::pin(async move { Ok(expired) })
    }
}
