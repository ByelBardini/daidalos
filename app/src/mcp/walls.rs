//! Paredes, portas e janelas.

mod openings;
mod segments;

use daidalos_api::library::MapId;
use daidalos_core::document::LayerContent;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use serde_json::json;

use super::edit_session::Draft;
use super::failure::ToolFailure;
use super::reply;
use super::server::DaidalosServer;
pub(super) use openings::EditOpenings;
pub(super) use segments::EditWalls;

const fn is_walls(content: &LayerContent) -> bool {
    matches!(content, LayerContent::Walls { .. })
}

const WALLS_LAYER: (&str, fn(&LayerContent) -> bool) = ("walls", is_walls);

#[tool_router(router = walls_router, vis = "pub(super)")]
impl DaidalosServer {
    #[tool(
        description = "Add, change or remove walls (polylines in cells, open or closed, with \
                       thickness and color or texture). Changing a wall keeps its doors and \
                       windows. One edit; if an operation is refused nothing is saved."
    )]
    pub(super) async fn edit_walls(
        &self,
        Parameters(ask): Parameters<EditWalls>,
    ) -> Result<String, ToolFailure> {
        let ports = self.ports.clone();
        let mut created = Vec::new();
        let map_id = MapId::new(&ask.map_id);
        let edited = self.sessions.edit(&map_id, |document| {
            created.clear();
            Draft::of_operations(document, &ask.operations, |draft, operation| {
                created.extend(segments::apply(draft, operation, &ports)?);
                Ok(())
            })
        });
        let doc_version = edited.await?.doc_version;
        reply::json(&json!({ "doc_version": doc_version, "created": created }))
    }

    #[tool(
        description = "Add, change or remove doors and windows. To add, give a map point on a \
                       wall (within 0.5 cell): the opening is centered there on that segment. \
                       One edit; if an operation is refused nothing is saved."
    )]
    pub(super) async fn edit_openings(
        &self,
        Parameters(ask): Parameters<EditOpenings>,
    ) -> Result<String, ToolFailure> {
        let ids = self.ports.ids.clone();
        let mut created = Vec::new();
        let map_id = MapId::new(&ask.map_id);
        let edited = self.sessions.edit(&map_id, |document| {
            created.clear();
            Draft::of_operations(document, &ask.operations, |draft, operation| {
                created.extend(openings::apply(draft, operation, ids.as_ref())?);
                Ok(())
            })
        });
        let doc_version = edited.await?.doc_version;
        reply::json(&json!({ "doc_version": doc_version, "created": created }))
    }
}

#[cfg(test)]
mod tests;
