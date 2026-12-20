//! Camadas, grid, área de exportação e notas do mestre.

mod notes;
mod settings;
mod stack;

use daidalos_api::library::MapId;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use serde_json::json;

use super::edit_session::Draft;
use super::failure::ToolFailure;
use super::reply;
use super::server::DaidalosServer;
pub(super) use notes::EditNotes;
pub(super) use settings::EditMapSettings;
pub(super) use stack::EditLayers;

#[tool_router(router = layers_router, vis = "pub(super)")]
impl DaidalosServer {
    #[tool(
        description = "Add, rename, reorder, show/hide, lock, change the opacity of or remove \
                       layers. All operations are applied in order as one edit; if one is refused \
                       nothing is saved. Index 0 is the bottom layer."
    )]
    pub(super) async fn edit_layers(
        &self,
        Parameters(ask): Parameters<EditLayers>,
    ) -> Result<String, ToolFailure> {
        let ids = self.ports.ids.clone();
        let mut created = Vec::new();
        let map_id = MapId::new(&ask.map_id);
        let edited = self.sessions.edit(&map_id, |document| {
            created.clear();
            Draft::of_operations(document, &ask.operations, |draft, operation| {
                created.extend(stack::apply(draft, operation, ids.as_ref())?);
                Ok(())
            })
        });
        let doc_version = edited.await?.doc_version;
        reply::json(&json!({ "doc_version": doc_version, "created": created }))
    }

    #[tool(
        description = "Change the grid's look (only the fields given) and mark or clear the \
                       export area, in cells."
    )]
    pub(super) async fn edit_map_settings(
        &self,
        Parameters(ask): Parameters<EditMapSettings>,
    ) -> Result<String, ToolFailure> {
        let map_id = MapId::new(&ask.map_id);
        let edited = self
            .sessions
            .edit(&map_id, |document| settings::commands(document, &ask));
        let doc_version = edited.await?.doc_version;
        reply::json(&json!({ "doc_version": doc_version }))
    }

    #[tool(
        description = "Add, change, move or remove game master notes (pins, never exported in \
                       the players' image). One edit; if an operation is refused nothing is saved."
    )]
    pub(super) async fn edit_notes(
        &self,
        Parameters(ask): Parameters<EditNotes>,
    ) -> Result<String, ToolFailure> {
        let ids = self.ports.ids.clone();
        let mut created = Vec::new();
        let map_id = MapId::new(&ask.map_id);
        let edited = self.sessions.edit(&map_id, |document| {
            created.clear();
            Draft::of_operations(document, &ask.operations, |draft, operation| {
                created.extend(notes::apply(draft, operation, ids.as_ref())?);
                Ok(())
            })
        });
        let doc_version = edited.await?.doc_version;
        reply::json(&json!({ "doc_version": doc_version, "created": created }))
    }
}

#[cfg(test)]
mod tests;
