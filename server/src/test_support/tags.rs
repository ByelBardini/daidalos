//! As tags em memória, com os mapas (`owner`, `id`, vivo) e as ligações que as
//! regras do repositório conferem.

use std::sync::{Mutex, PoisonError};

use daidalos_core::library::TagName;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::modules::tags::{
    MapTagsChange, MapTagsWrite, Tag, TagEntry, TagRepository, TagRepositoryFuture, TagWrite,
};

/// Tags, mapas e ligações em `Vec`s, com a mesma regra do Postgres: nome único
/// por dono sem caixa, dono em tudo e só mapa vivo no `PUT`.
#[derive(Default)]
pub(crate) struct InMemoryTagRepository {
    tags: Mutex<Vec<Tag>>,
    maps: Mutex<Vec<(Uuid, Uuid, bool)>>,
    links: Mutex<Vec<(Uuid, Uuid)>>,
    touched: Mutex<Vec<(Uuid, OffsetDateTime)>>,
}

impl InMemoryTagRepository {
    pub(crate) fn add_map(&self, owner_id: Uuid, map: Uuid, live: bool) {
        let mut maps = self.maps.lock().unwrap_or_else(PoisonError::into_inner);
        maps.push((owner_id, map, live));
    }

    /// As ligações `(mapa, tag)` gravadas.
    pub(crate) fn links(&self) -> Vec<(Uuid, Uuid)> {
        self.links
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Os `updated_at` gravados por `PUT`, por mapa.
    pub(crate) fn touched(&self) -> Vec<(Uuid, OffsetDateTime)> {
        self.touched
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn entry_of(&self, tag: &Tag) -> TagEntry {
        let links = self.links.lock().unwrap_or_else(PoisonError::into_inner);
        let maps = self.maps.lock().unwrap_or_else(PoisonError::into_inner);
        let live = |map: &Uuid| maps.iter().any(|(_, id, live)| id == map && *live);
        let count = links
            .iter()
            .filter(|(map, linked)| *linked == tag.id && live(map))
            .count();
        TagEntry {
            tag: tag.clone(),
            map_count: u32::try_from(count).unwrap_or(u32::MAX),
        }
    }

    fn name_taken(tags: &[Tag], owner_id: Uuid, id: Uuid, name: &TagName) -> bool {
        tags.iter().any(|stored| {
            stored.owner_id == owner_id && stored.id != id && stored.name.folded() == name.folded()
        })
    }

    fn insert_now(&self, tag: &Tag) -> TagWrite {
        let mut tags = self.tags.lock().unwrap_or_else(PoisonError::into_inner);
        if Self::name_taken(&tags, tag.owner_id, tag.id, &tag.name) {
            return TagWrite::NameTaken;
        }
        tags.push(tag.clone());
        drop(tags);
        TagWrite::Saved(self.entry_of(tag))
    }

    fn rename_now(&self, owner_id: Uuid, id: Uuid, name: &TagName) -> TagWrite {
        let mut tags = self.tags.lock().unwrap_or_else(PoisonError::into_inner);
        if Self::name_taken(&tags, owner_id, id, name) {
            return TagWrite::NameTaken;
        }
        let found = tags
            .iter_mut()
            .find(|tag| tag.id == id && tag.owner_id == owner_id);
        let Some(tag) = found else {
            return TagWrite::Missing;
        };
        tag.name = name.clone();
        let renamed = tag.clone();
        drop(tags);
        TagWrite::Saved(self.entry_of(&renamed))
    }

    fn delete_now(&self, owner_id: Uuid, id: Uuid) -> bool {
        let mut tags = self.tags.lock().unwrap_or_else(PoisonError::into_inner);
        let before = tags.len();
        tags.retain(|tag| !(tag.id == id && tag.owner_id == owner_id));
        if tags.len() == before {
            return false;
        }
        let mut links = self.links.lock().unwrap_or_else(PoisonError::into_inner);
        links.retain(|(_, tag)| *tag != id);
        true
    }

    fn refusal_of(&self, change: &MapTagsChange) -> MapTagsWrite {
        let maps = self.maps.lock().unwrap_or_else(PoisonError::into_inner);
        if !maps.contains(&(change.owner_id, change.map_id, true)) {
            return MapTagsWrite::MapMissing;
        }
        let tags = self.tags.lock().unwrap_or_else(PoisonError::into_inner);
        let owned = |id: &Uuid| {
            tags.iter()
                .any(|tag| tag.id == *id && tag.owner_id == change.owner_id)
        };
        if !change.tag_ids.iter().all(owned) {
            return MapTagsWrite::TagMissing;
        }
        MapTagsWrite::Saved
    }

    fn set_now(&self, change: &MapTagsChange) -> MapTagsWrite {
        let refused = self.refusal_of(change);
        if refused != MapTagsWrite::Saved {
            return refused;
        }
        let mut links = self.links.lock().unwrap_or_else(PoisonError::into_inner);
        links.retain(|(map, _)| *map != change.map_id);
        links.extend(change.tag_ids.iter().map(|tag| (change.map_id, *tag)));
        let mut touched = self.touched.lock().unwrap_or_else(PoisonError::into_inner);
        touched.push((change.map_id, change.at));
        MapTagsWrite::Saved
    }
}

impl TagRepository for InMemoryTagRepository {
    fn list(&self, owner_id: Uuid) -> TagRepositoryFuture<'_, Vec<TagEntry>> {
        let mut owned: Vec<Tag> = self
            .tags
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|tag| tag.owner_id == owner_id)
            .cloned()
            .collect();
        owned.sort_by_key(|tag| (tag.name.folded(), tag.id));
        let entries = owned.iter().map(|tag| self.entry_of(tag)).collect();
        Box::pin(async move { Ok(entries) })
    }

    fn insert<'a>(&'a self, tag: &'a Tag) -> TagRepositoryFuture<'a, TagWrite> {
        let written = self.insert_now(tag);
        Box::pin(async move { Ok(written) })
    }

    fn rename<'a>(
        &'a self,
        owner_id: Uuid,
        id: Uuid,
        name: &'a TagName,
    ) -> TagRepositoryFuture<'a, TagWrite> {
        let written = self.rename_now(owner_id, id, name);
        Box::pin(async move { Ok(written) })
    }

    fn delete(&self, owner_id: Uuid, id: Uuid) -> TagRepositoryFuture<'_, bool> {
        let deleted = self.delete_now(owner_id, id);
        Box::pin(async move { Ok(deleted) })
    }

    fn set_map_tags<'a>(
        &'a self,
        change: &'a MapTagsChange,
    ) -> TagRepositoryFuture<'a, MapTagsWrite> {
        let written = self.set_now(change);
        Box::pin(async move { Ok(written) })
    }
}
