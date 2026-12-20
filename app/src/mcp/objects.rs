//! Objetos e Dispersão.

mod edit;
mod params;
mod place;
mod scatter;

use daidalos_api::library::MapId;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use serde_json::json;

use super::catalog::object_entries;
use super::failure::ToolFailure;
use super::reply;
use super::server::DaidalosServer;
use crate::services::IdSource;
pub(super) use params::{EditObjects, PlaceObjects, ScatterObjects};

/// De onde vêm os ids novos e onde anotar os que a chamada criou.
struct Made<'a> {
    ids: &'a dyn IdSource,
    created: &'a mut Vec<String>,
}

#[tool_router(router = objects_router, vis = "pub(super)")]
impl DaidalosServer {
    #[tool(
        description = "Put objects on a map. asset is an id or hash from list_catalog; x, y is \
                       the object's center in cells. Size comes from the catalog, and so do the \
                       light and shadow of kit objects unless given. One edit; if an object is \
                       refused nothing is saved."
    )]
    pub(super) async fn place_objects(
        &self,
        Parameters(ask): Parameters<PlaceObjects>,
    ) -> Result<String, ToolFailure> {
        let objects = place::resolved(&ask.objects, &object_entries(&self.ports)?)?;
        let ids = self.ports.ids.clone();
        let mut created = Vec::new();
        let map_id = MapId::new(&ask.map_id);
        let edited = self.sessions.edit(&map_id, |document| {
            created.clear();
            let layer = ask.layer_id.as_deref();
            let mut made = Made {
                ids: ids.as_ref(),
                created: &mut created,
            };
            place::commands(document, layer, &objects, &mut made)
        });
        let edited = edited.await?;
        reply::json(&json!({ "doc_version": edited.doc_version, "created": created }))
    }

    #[tool(
        description = "Move, rotate, scale, mirror, tint, light, group, reorder, duplicate or \
                       remove placed objects (ids from get_map). Each operation acts on exactly \
                       the ids given (group and ungroup also take their group mates), all from \
                       one layer. One edit; if an operation is refused nothing is saved."
    )]
    pub(super) async fn edit_objects(
        &self,
        Parameters(ask): Parameters<EditObjects>,
    ) -> Result<String, ToolFailure> {
        let ids = self.ports.ids.clone();
        let mut created = Vec::new();
        let map_id = MapId::new(&ask.map_id);
        let edited = self.sessions.edit(&map_id, |document| {
            created.clear();
            let made = Made {
                ids: ids.as_ref(),
                created: &mut created,
            };
            edit::commands(document, &ask.operations, made)
        });
        let edited = edited.await?;
        reply::json(&json!({ "doc_version": edited.doc_version, "created": created }))
    }

    #[tool(
        description = "Scatter objects along a path like the editor's scatter brush: give either \
                       objects (ids or hashes) or the name of a saved set. The same seed, path \
                       and brush give the same result."
    )]
    pub(super) async fn scatter_objects(
        &self,
        Parameters(ask): Parameters<ScatterObjects>,
    ) -> Result<String, ToolFailure> {
        let plan = scatter::Plan::new(&ask, &self.ports)?;
        let ids = self.ports.ids.clone();
        let mut created = Vec::new();
        let map_id = MapId::new(&ask.map_id);
        let edited = self.sessions.edit(&map_id, |document| {
            created.clear();
            let layer = ask.layer_id.as_deref();
            let mut made = Made {
                ids: ids.as_ref(),
                created: &mut created,
            };
            plan.commands(document, layer, &mut made)
        });
        let edited = edited.await?;
        reply::json(&json!({
            "doc_version": edited.doc_version,
            "seed": plan.seed(),
            "created": created,
        }))
    }
}

#[cfg(test)]
mod tests;
