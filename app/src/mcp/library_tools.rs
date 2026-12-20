//! Mapas, pastas, tags e lixeira. Apagar é sempre mandar para a lixeira: não há
//! ferramenta que apague de vez, esvazie ou apague tag.

use daidalos_api::folders::{CreateFolderRequest, UpdateFolderRequest};
use daidalos_api::library::{FolderId, MapId, TagId};
use daidalos_api::maps::{CreateMapRequest, MapListQuery, MapScope, MapSort, SearchText};
use daidalos_api::trash::TrashKind;
use daidalos_core::library::{FolderName, MapName, TagName};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use serde_json::json;

use super::failure::ToolFailure;
use super::reply;
use super::server::DaidalosServer;

mod change;
mod params;

use change::{MapChange, MapView};
use params::{CreateMap, ItemKind, ItemRef, ListMaps, SaveFolder, SortOrder, UpdateMap};

/// Como o modelo escreve a raiz da biblioteca.
const ROOT: &str = "root";

fn folder_target(id: &str) -> Option<FolderId> {
    (id != ROOT).then(|| FolderId::new(id))
}

fn folder_name(text: &str) -> Result<FolderName, ToolFailure> {
    FolderName::new(text).map_err(|error| ToolFailure::invalid("name", &text, &error))
}

fn map_name(text: &str) -> Result<MapName, ToolFailure> {
    MapName::new(text).map_err(|error| ToolFailure::invalid("name", &text, &error))
}

fn sort_of(order: Option<SortOrder>) -> MapSort {
    match order {
        None | Some(SortOrder::Edited) => MapSort::Edited,
        Some(SortOrder::Name) => MapSort::Name,
        Some(SortOrder::Created) => MapSort::Created,
    }
}

impl DaidalosServer {
    async fn list_scope(&self, ask: &ListMaps) -> Result<MapScope, ToolFailure> {
        match (&ask.folder_id, &ask.tag, &ask.search) {
            (folder, None, None) => Ok(MapScope::Folder(folder.as_deref().and_then(folder_target))),
            (None, Some(tag), None) => Ok(MapScope::Tag(self.tag_named(tag).await?)),
            (None, None, Some(text)) => SearchText::new(text)
                .map(MapScope::Search)
                .map_err(|error| ToolFailure::invalid("search", text, &error)),
            _ => Err(ToolFailure::invalid(
                "filter",
                &(&ask.folder_id, &ask.tag, &ask.search),
                &"expected at most one of folder_id, tag or search",
            )),
        }
    }

    async fn tag_named(&self, name: &str) -> Result<TagId, ToolFailure> {
        let wanted = TagName::new(name)
            .map_err(|error| ToolFailure::invalid("tag", &name, &error))?
            .folded();
        let listed = self.ports.library.list_tags().await;
        let tags = listed
            .map_err(|failure| ToolFailure::library(failure, "tags"))?
            .tags;
        let found = tags.into_iter().find(|tag| tag.name.folded() == wanted);
        found.map(|tag| tag.id).ok_or_else(|| {
            ToolFailure::invalid("tag", &name, &"not found, expected a name from list_tags")
        })
    }

    async fn require_folder(&self, id: &FolderId) -> Result<(), ToolFailure> {
        let listed = self.ports.library.list_folders().await;
        let folders = listed.map_err(|failure| ToolFailure::library(failure, "folders"))?;
        if folders.folders.iter().any(|folder| folder.id == *id) {
            return Ok(());
        }
        let subject = format!("folder_id {:?}", id.as_str());
        Err(ToolFailure::library(
            crate::services::LibraryFailure::NotFound,
            &subject,
        ))
    }
}

#[tool_router(router = library_router, vis = "pub(super)")]
impl DaidalosServer {
    #[tool(
        description = "List maps. With no filter lists the root folder; otherwise give one of \
                       folder_id (\"root\" or an id), tag (a tag name) or search (part of a name)."
    )]
    pub(super) async fn list_maps(
        &self,
        Parameters(ask): Parameters<ListMaps>,
    ) -> Result<String, ToolFailure> {
        let query = MapListQuery {
            scope: self.list_scope(&ask).await?,
            sort: sort_of(ask.sort),
        };
        let listed = self.ports.library.list_maps(&query).await;
        let maps = listed
            .map_err(|failure| ToolFailure::library(failure, "maps"))?
            .maps;
        let maps: Vec<MapView> = maps.into_iter().map(MapView::from).collect();
        reply::json(&json!({ "maps": maps }))
    }

    #[tool(description = "Create an empty map, with one layer of each type.")]
    pub(super) async fn create_map(
        &self,
        Parameters(ask): Parameters<CreateMap>,
    ) -> Result<String, ToolFailure> {
        let request = CreateMapRequest {
            name: map_name(&ask.name)?,
            folder_id: ask.folder_id.as_deref().and_then(folder_target),
        };
        let created = self.ports.library.create_map(&request).await;
        let subject = format!("folder_id {:?}", ask.folder_id.as_deref().unwrap_or(ROOT));
        let map = created.map_err(|failure| ToolFailure::library(failure, &subject))?;
        reply::json(&MapView::from(map))
    }

    #[tool(
        description = "Rename, move, duplicate or retag a map. With duplicate = true the other \
                       changes apply to the copy. tags replaces the whole list; a tag that does \
                       not exist is created."
    )]
    pub(super) async fn update_map(
        &self,
        Parameters(ask): Parameters<UpdateMap>,
    ) -> Result<String, ToolFailure> {
        let change = MapChange::parse(&ask)?;
        let map = self.apply_change(&MapId::new(ask.map_id), change).await?;
        reply::json(&MapView::from(map))
    }

    #[tool(description = "List the folders, with their parents and counts.")]
    pub(super) async fn list_folders(&self) -> Result<String, ToolFailure> {
        let listed = self.ports.library.list_folders().await;
        reply::json(&listed.map_err(|failure| ToolFailure::library(failure, "folders"))?)
    }

    #[tool(
        description = "Create a folder (no folder_id) or rename and/or move one. parent_id is \
                       \"root\" or a folder id."
    )]
    pub(super) async fn save_folder(
        &self,
        Parameters(ask): Parameters<SaveFolder>,
    ) -> Result<String, ToolFailure> {
        match &ask.folder_id {
            None => self.create_folder(&ask).await,
            Some(id) => self.change_folder(&FolderId::new(id), &ask).await,
        }
    }

    #[tool(description = "List the tags, with how many maps use each.")]
    pub(super) async fn list_tags(&self) -> Result<String, ToolFailure> {
        let listed = self.ports.library.list_tags().await;
        reply::json(&listed.map_err(|failure| ToolFailure::library(failure, "tags"))?)
    }

    #[tool(description = "List the trash: maps and folders that can still be restored.")]
    pub(super) async fn list_trash(&self) -> Result<String, ToolFailure> {
        let listed = self.ports.library.list_trash().await;
        let trash = listed.map_err(|failure| ToolFailure::library(failure, "trash"))?;
        let items: Vec<_> = trash.items.iter().map(change::trash_view).collect();
        reply::json(&json!({ "items": items }))
    }

    #[tool(description = "Move a map, or a folder and everything in it, to the trash.")]
    pub(super) async fn trash_item(
        &self,
        Parameters(item): Parameters<ItemRef>,
    ) -> Result<String, ToolFailure> {
        let library = &self.ports.library;
        let done = match item.kind {
            ItemKind::Map => library.trash_map(&MapId::new(&item.id)).await,
            ItemKind::Folder => library.trash_folder(&FolderId::new(&item.id)).await,
        };
        done.map_err(|failure| ToolFailure::library(failure, &item.subject()))?;
        reply::json(&json!({ "trashed": item.id }))
    }

    #[tool(description = "Restore a map or folder from the trash.")]
    pub(super) async fn restore_item(
        &self,
        Parameters(item): Parameters<ItemRef>,
    ) -> Result<String, ToolFailure> {
        let kind = match item.kind {
            ItemKind::Map => TrashKind::Map,
            ItemKind::Folder => TrashKind::Folder,
        };
        let restored = self.ports.library.restore(kind, &item.id).await;
        let restored =
            restored.map_err(|failure| ToolFailure::library(failure, &item.subject()))?;
        reply::json(&restored)
    }
}

impl DaidalosServer {
    async fn create_folder(&self, ask: &SaveFolder) -> Result<String, ToolFailure> {
        let Some(name) = &ask.name else {
            let reason = "expected a name for a new folder (or a folder_id to change one)";
            return Err(ToolFailure::invalid("name", &ask.name, &reason));
        };
        let request = CreateFolderRequest {
            name: folder_name(name)?,
            parent_id: ask.parent_id.as_deref().and_then(folder_target),
        };
        let created = self.ports.library.create_folder(&request).await;
        let subject = format!("parent_id {:?}", ask.parent_id.as_deref().unwrap_or(ROOT));
        reply::json(&created.map_err(|failure| ToolFailure::library(failure, &subject))?)
    }

    async fn change_folder(&self, id: &FolderId, ask: &SaveFolder) -> Result<String, ToolFailure> {
        let name = ask.name.as_deref().map(folder_name).transpose()?;
        let parent = ask.parent_id.as_deref().map(folder_target);
        let request = UpdateFolderRequest::new(name, parent)
            .map_err(|error| ToolFailure::invalid("folder_id", &id.as_str(), &error))?;
        let changed = self.ports.library.update_folder(id, &request).await;
        let subject = format!("folder_id {:?}, parent_id {:?}", id.as_str(), ask.parent_id);
        reply::json(&changed.map_err(|failure| ToolFailure::library(failure, &subject))?)
    }
}

#[cfg(test)]
mod tests;
