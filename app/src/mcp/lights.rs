//! Luzes e iluminação.

mod edit;
mod params;

use daidalos_api::library::MapId;
use daidalos_core::document::{LayerContent, LayerId, MapDocument};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use serde_json::json;

use super::edit_session::layer_id;
use super::failure::ToolFailure;
use super::reply;
use super::server::DaidalosServer;
pub(super) use params::{EditLights, LightChoice};

/// A camada pedida ou, sem pedido, a primeira do tipo (de baixo para cima).
pub(super) fn layer_or_first(
    document: &MapDocument,
    wanted: Option<&str>,
    kind: &str,
    is_kind: fn(&LayerContent) -> bool,
) -> Result<LayerId, ToolFailure> {
    if let Some(text) = wanted {
        return layer_id(text);
    }
    let mut layers = document.layers().iter();
    let first = layers.find(|layer| is_kind(layer.content()));
    let missing = || {
        ToolFailure::new(format!(
            "the map has no {kind} layer, expected one; add it with edit_layers"
        ))
    };
    first
        .map(daidalos_core::document::Layer::id)
        .ok_or_else(missing)
}

#[tool_router(router = lights_router, vis = "pub(super)")]
impl DaidalosServer {
    #[tool(
        description = "Lighting of a map: turn it on or off (enabled), set the ambient light, and \
                       add, change, move or remove point lights and light areas (ambient, magic \
                       darkness or glowing source). Walls cast shadows. Everything in one call is \
                       one edit; if an operation is refused nothing is saved."
    )]
    pub(super) async fn edit_lights(
        &self,
        Parameters(ask): Parameters<EditLights>,
    ) -> Result<String, ToolFailure> {
        let ids = self.ports.ids.clone();
        let mut created = Vec::new();
        let map_id = MapId::new(&ask.map_id);
        let edited = self.sessions.edit(&map_id, |document| {
            created.clear();
            edit::commands(document, &ask, ids.as_ref(), &mut created)
        });
        let edited = edited.await?;
        reply::json(&json!({ "doc_version": edited.doc_version, "created": created }))
    }
}

#[cfg(test)]
mod tests;
