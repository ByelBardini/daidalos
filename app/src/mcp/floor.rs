//! Pintura e Borracha do chão.

mod erase;
mod items;
mod paint;

use daidalos_api::library::MapId;
use daidalos_core::document::{LayerContent, LayerId, MapDocument};
use daidalos_core::geometry::WorldPoint;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::schemars::JsonSchema;
use rmcp::{tool, tool_router};
use serde::Deserialize;
use serde_json::json;

use super::edit_session::{Draft, layer_id};
use super::failure::ToolFailure;
use super::reply;
use super::server::DaidalosServer;
pub(super) use erase::EraseFloor;
use items::FloorItem;
pub(super) use paint::PaintSpec;

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(super) struct PaintFloor {
    /// The map to paint.
    map_id: String,
    /// A floor layer. Default: the first one of the map.
    layer_id: Option<String>,
    /// Painted in order, the later ones on top.
    items: Vec<FloorItem>,
}

/// O ponto do mapa escrito como `[x, y]`.
pub(super) fn point([x, y]: [f32; 2]) -> Result<WorldPoint, ToolFailure> {
    WorldPoint::new(x, y).map_err(|error| ToolFailure::invalid("point", &[x, y], &error))
}

pub(super) fn points(list: &[[f32; 2]]) -> Result<Vec<WorldPoint>, ToolFailure> {
    list.iter().map(|&pair| point(pair)).collect()
}

/// A camada pedida ou, sem pedido, a primeira (de baixo) do tipo `kind`. O tipo
/// da pedida quem confere é o comando do core.
pub(super) fn target_layer(
    document: &MapDocument,
    wanted: Option<&str>,
    (kind, is_kind): (&str, fn(&LayerContent) -> bool),
) -> Result<LayerId, ToolFailure> {
    if let Some(text) = wanted {
        return layer_id(text);
    }
    let found = document
        .layers()
        .iter()
        .find(|layer| is_kind(layer.content()));
    found
        .map(daidalos_core::document::Layer::id)
        .ok_or_else(|| {
            ToolFailure::new(format!(
                "this map has no {kind} layer, expected one; add it with edit_layers"
            ))
        })
}

const fn is_floor(content: &LayerContent) -> bool {
    matches!(content, LayerContent::Floor { .. })
}

pub(super) const FLOOR_LAYER: (&str, fn(&LayerContent) -> bool) = ("floor", is_floor);

#[tool_router(router = floor_router, vis = "pub(super)")]
impl DaidalosServer {
    #[tool(
        description = "Paint the floor: rects, ellipses and polygons (fill and/or outline), \
                       brush strokes and whole cells, each with a color or a texture from \
                       list_catalog. One edit; if an item is refused nothing is saved."
    )]
    pub(super) async fn paint_floor(
        &self,
        Parameters(ask): Parameters<PaintFloor>,
    ) -> Result<String, ToolFailure> {
        let ports = self.ports.clone();
        let mut created = Vec::new();
        let map_id = MapId::new(&ask.map_id);
        let edited = self.sessions.edit(&map_id, |document| {
            created.clear();
            let layer = target_layer(document, ask.layer_id.as_deref(), FLOOR_LAYER)?;
            Draft::of_operations(document, &ask.items, |draft, item| {
                created.push(items::add(draft, layer, item, &ports)?);
                Ok(())
            })
        });
        let doc_version = edited.await?.doc_version;
        reply::json(&json!({ "doc_version": doc_version, "created": created }))
    }

    #[tool(
        description = "Erase floor: remove whole items by shape id, or cut with a round stroke \
                       that clips every item of the layer it touches. One edit; if an operation \
                       is refused nothing is saved."
    )]
    pub(super) async fn erase_floor(
        &self,
        Parameters(ask): Parameters<EraseFloor>,
    ) -> Result<String, ToolFailure> {
        let mut erased = erase::Erased::default();
        let map_id = MapId::new(&ask.map_id);
        let edited = self.sessions.edit(&map_id, |document| {
            erased = erase::Erased::default();
            Draft::of_operations(document, &ask.operations, |draft, operation| {
                erase::apply(draft, operation, &mut erased)
            })
        });
        let doc_version = edited.await?.doc_version;
        reply::json(&json!({
            "doc_version": doc_version,
            "removed": erased.removed,
            "cut": erased.cut,
        }))
    }
}

#[cfg(test)]
mod tests;
