//! A mudança de um mapa (validada inteira antes da primeira escrita) e o que a
//! resposta mostra de um mapa e de um item da lixeira.

use std::collections::HashSet;

use daidalos_api::library::{FolderId, MapId, TagId, UnixMillis};
use daidalos_api::maps::{MapSummary, MoveMapRequest, RenameMapRequest, SetMapTagsRequest};
use daidalos_api::tags::CreateTagRequest;
use daidalos_api::trash::TrashItem;
use daidalos_core::library::{MAX_TAGS_PER_MAP, MapName, TagName};
use serde::Serialize;

use super::params::UpdateMap;
use super::{folder_target, map_name};
use crate::mcp::failure::ToolFailure;
use crate::mcp::server::DaidalosServer;
use crate::services::LibraryFailure;

/// Quantas vezes o nome é regravado quando o mapa muda por fora no meio.
const RENAME_ATTEMPTS: u8 = 3;

/// O que o modelo vê de um mapa.
#[derive(Debug, Serialize)]
pub(super) struct MapView {
    id: MapId,
    name: MapName,
    folder_id: Option<FolderId>,
    doc_version: u64,
    updated_at: UnixMillis,
    tags: Vec<TagName>,
}

impl From<MapSummary> for MapView {
    fn from(map: MapSummary) -> Self {
        Self {
            id: map.id,
            name: map.name,
            folder_id: map.folder_id,
            doc_version: map.doc_version,
            updated_at: map.updated_at,
            tags: map.tags.into_iter().map(|tag| tag.name).collect(),
        }
    }
}

/// O item da lixeira sem a prévia visual.
pub(super) fn trash_view(item: &TrashItem) -> serde_json::Value {
    serde_json::json!({
        "kind": item.kind,
        "id": item.id,
        "name": item.name,
        "origin": item.origin,
        "deleted_at": item.deleted_at,
        "purge_at": item.purge_at,
        "contents": item.contents,
    })
}

/// O pedido de `update_map` já validado.
pub(super) struct MapChange {
    name: Option<MapName>,
    #[expect(
        clippy::option_option,
        reason = "ausente = fica onde está e Some(None) = raiz"
    )]
    folder: Option<Option<FolderId>>,
    tags: Option<Vec<TagName>>,
    duplicate: bool,
}

impl MapChange {
    pub(super) fn parse(ask: &UpdateMap) -> Result<Self, ToolFailure> {
        let change = Self {
            name: ask.name.as_deref().map(map_name).transpose()?,
            folder: ask.folder_id.as_deref().map(folder_target),
            tags: ask.tags.as_deref().map(distinct_tags).transpose()?,
            duplicate: ask.duplicate,
        };
        let changes_nothing = change.name.is_none()
            && change.folder.is_none()
            && change.tags.is_none()
            && !change.duplicate;
        if changes_nothing {
            let reason = "nothing to change, expected name, folder_id, duplicate or tags";
            return Err(ToolFailure::invalid("map_id", &ask.map_id, &reason));
        }
        Ok(change)
    }
}

/// Os nomes sem repetição (maiúscula não distingue), dentro do limite.
fn distinct_tags(names: &[String]) -> Result<Vec<TagName>, ToolFailure> {
    let mut seen = HashSet::new();
    let mut tags = Vec::new();
    for name in names {
        let tag = TagName::new(name).map_err(|error| ToolFailure::invalid("tag", name, &error))?;
        if seen.insert(tag.folded()) {
            tags.push(tag);
        }
    }
    if tags.len() > MAX_TAGS_PER_MAP {
        let reason = format!(
            "a map can have at most {MAX_TAGS_PER_MAP} tags, got {}",
            tags.len()
        );
        return Err(ToolFailure::invalid("tags", &names, &reason));
    }
    Ok(tags)
}

fn refused(id: &MapId) -> impl Fn(LibraryFailure) -> ToolFailure {
    let subject = format!("map_id {:?}", id.as_str());
    move |failure| ToolFailure::library(failure, &subject)
}

impl DaidalosServer {
    /// Confere o mapa e a pasta antes de escrever; com `duplicate`, o resto vai
    /// para a cópia.
    pub(super) async fn apply_change(
        &self,
        id: &MapId,
        change: MapChange,
    ) -> Result<MapSummary, ToolFailure> {
        let target = self.change_target(id, &change).await?;
        if let Some(name) = change.name {
            self.rename(&target, name).await?;
        }
        if let Some(folder_id) = change.folder {
            self.move_to(&target, folder_id).await?;
        }
        if let Some(tags) = change.tags {
            self.retag(&target, tags).await?;
        }
        let map = self.ports.library.get_map(&target).await;
        Ok(map.map_err(refused(&target))?.summary)
    }

    async fn change_target(&self, id: &MapId, change: &MapChange) -> Result<MapId, ToolFailure> {
        let library = &self.ports.library;
        library.get_map(id).await.map_err(refused(id))?;
        if let Some(Some(folder)) = &change.folder {
            self.require_folder(folder).await?;
        }
        if !change.duplicate {
            return Ok(id.clone());
        }
        Ok(library.duplicate_map(id).await.map_err(refused(id))?.id)
    }

    async fn move_to(&self, id: &MapId, folder_id: Option<FolderId>) -> Result<(), ToolFailure> {
        let request = MoveMapRequest { folder_id };
        let moved = self.ports.library.move_map(id, &request).await;
        moved.map(drop).map_err(refused(id))
    }

    async fn rename(&self, id: &MapId, name: MapName) -> Result<(), ToolFailure> {
        let library = &self.ports.library;
        for attempt in 1..=RENAME_ATTEMPTS {
            let current = library.get_map(id).await.map_err(refused(id))?;
            let request = RenameMapRequest {
                doc_version: current.summary.doc_version,
                name: name.clone(),
            };
            match library.rename_map(id, &request).await {
                Err(LibraryFailure::VersionConflict) if attempt < RENAME_ATTEMPTS => {}
                done => return done.map(drop).map_err(refused(id)),
            }
        }
        Ok(())
    }

    async fn retag(&self, id: &MapId, names: Vec<TagName>) -> Result<(), ToolFailure> {
        let mut tag_ids = Vec::with_capacity(names.len());
        for name in names {
            tag_ids.push(self.tag_id_for(name).await?);
        }
        let request = SetMapTagsRequest::new(tag_ids)
            .map_err(|error| ToolFailure::invalid("tags", &id.as_str(), &error))?;
        let set = self.ports.library.set_map_tags(id, &request).await;
        set.map(drop).map_err(refused(id))
    }

    /// O id da tag com esse nome, criando a que falta.
    async fn tag_id_for(&self, name: TagName) -> Result<TagId, ToolFailure> {
        let subject = format!("tag {:?}", name.as_str());
        let failed = |failure| ToolFailure::library(failure, &subject);
        let tags = self.ports.library.list_tags().await.map_err(failed)?.tags;
        let wanted = name.folded();
        if let Some(tag) = tags.into_iter().find(|tag| tag.name.folded() == wanted) {
            return Ok(tag.id);
        }
        let request = CreateTagRequest { name };
        let created = self.ports.library.create_tag(&request).await;
        Ok(created.map_err(failed)?.id)
    }
}
