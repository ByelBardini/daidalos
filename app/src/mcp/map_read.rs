//! Leitura do mapa (`get_map`): o resumo, ou os itens de uma camada em páginas.

use daidalos_api::library::MapId;
use daidalos_api::maps::MapResponse;
use daidalos_core::document::{Layer, LayerContent, MapDocument, numbered_notes};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::schemars::JsonSchema;
use rmcp::{tool, tool_router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::edit_session::layer_id;
use super::failure::ToolFailure;
use super::reply;
use super::server::DaidalosServer;

/// Quantos itens de uma camada vão numa resposta.
const PAGE_ITEMS: usize = 200;

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(super) struct GetMap {
    /// The map to read.
    map_id: String,
    /// A layer id: returns that layer's items instead of the summary.
    layer_id: Option<String>,
    /// With `layer_id`: how many items to skip (default 0).
    #[serde(default)]
    offset: usize,
}

/// O nome do tipo de camada, o mesmo que `edit_layers` recebe.
pub(super) const fn layer_type(layer: &Layer) -> &'static str {
    match layer.content() {
        LayerContent::Floor { .. } => "floor",
        LayerContent::Walls { .. } => "walls",
        LayerContent::Objects { .. } => "objects",
        LayerContent::Lighting { .. } => "lighting",
        LayerContent::Notes { .. } => "notes",
    }
}

fn counts(layer: &Layer) -> Value {
    match layer.content() {
        LayerContent::Floor { shapes } => json!({ "shapes": shapes.len() }),
        LayerContent::Walls { walls } => {
            let openings: usize = walls.iter().map(|wall| wall.openings().len()).sum();
            json!({ "walls": walls.len(), "openings": openings })
        }
        LayerContent::Objects { objects } => json!({ "objects": objects.len() }),
        LayerContent::Lighting { lights, areas } => {
            json!({ "lights": lights.len(), "areas": areas.len() })
        }
        LayerContent::Notes { notes } => json!({ "notes": notes.len() }),
    }
}

fn layer_summary(layer: &Layer) -> Value {
    json!({
        "layer_id": layer.id(),
        "type": layer_type(layer),
        "name": layer.name(),
        "visible": layer.visible(),
        "locked": layer.locked(),
        "opacity": layer.opacity(),
        "counts": counts(layer),
    })
}

fn summary(map: &MapResponse) -> Value {
    let document = &map.document;
    let tags: Vec<_> = map.summary.tags.iter().map(|tag| &tag.name).collect();
    json!({
        "map_id": map.summary.id,
        "name": map.summary.name,
        "folder_id": map.summary.folder_id,
        "doc_version": map.summary.doc_version,
        "tags": tags,
        "grid": document.grid(),
        "background": document.background(),
        "lighting": document.lighting(),
        "export_area": document.export_area(),
        "content_bounds": document.content_bounds(),
        "layers": document.layers().iter().map(layer_summary).collect::<Vec<_>>(),
    })
}

fn item(value: &impl Serialize) -> Result<Value, ToolFailure> {
    serde_json::to_value(value)
        .map_err(|error| ToolFailure::new(format!("item could not be written as JSON: {error}")))
}

fn tagged(value: &impl Serialize, key: &str, tag: Value) -> Result<Value, ToolFailure> {
    let mut written = item(value)?;
    if let Some(fields) = written.as_object_mut() {
        fields.insert(key.to_owned(), tag);
    }
    Ok(written)
}

/// Os itens da camada, na ordem de desenho; luzes antes das áreas.
fn items(document: &MapDocument, layer: &Layer) -> Result<Vec<Value>, ToolFailure> {
    match layer.content() {
        LayerContent::Floor { shapes } => shapes.iter().map(item).collect(),
        LayerContent::Walls { walls } => walls.iter().map(item).collect(),
        LayerContent::Objects { objects } => objects.iter().map(item).collect(),
        LayerContent::Lighting { lights, areas } => {
            let lights = lights
                .iter()
                .map(|light| tagged(light, "item", json!("light")));
            let areas = areas.iter().map(|area| tagged(area, "item", json!("area")));
            lights.chain(areas).collect()
        }
        LayerContent::Notes { .. } => numbered_notes(document)
            .into_iter()
            .filter(|numbered| numbered.layer == layer.id())
            .map(|numbered| tagged(numbered.note, "number", json!(numbered.number)))
            .collect(),
    }
}

fn page(document: &MapDocument, layer: &Layer, offset: usize) -> Result<Value, ToolFailure> {
    let all = items(document, layer)?;
    let total = all.len();
    let shown: Vec<Value> = all.into_iter().skip(offset).take(PAGE_ITEMS).collect();
    let end = offset.saturating_add(shown.len());
    Ok(json!({
        "layer_id": layer.id(),
        "type": layer_type(layer),
        "total": total,
        "offset": offset,
        "next_offset": (end < total).then_some(end),
        "items": shown,
    }))
}

#[tool_router(router = map_read_router, vis = "pub(super)")]
impl DaidalosServer {
    #[tool(
        description = "Read a map. Without layer_id: name, grid, lighting, export area, the \
                       bounding box of the visible content and the layers (bottom first) with ids \
                       and item counts. With layer_id: that layer's items with ids and \
                       coordinates, at most 200 per call (use next_offset for the rest)."
    )]
    pub(super) async fn get_map(
        &self,
        Parameters(ask): Parameters<GetMap>,
    ) -> Result<String, ToolFailure> {
        let id = MapId::new(&ask.map_id);
        let read = self.ports.library.get_map(&id).await;
        let map = read.map_err(|failure| {
            ToolFailure::library(failure, &format!("map_id {:?}", ask.map_id))
        })?;
        let Some(wanted) = &ask.layer_id else {
            return reply::json(&summary(&map));
        };
        let layer = map.document.layer(layer_id(wanted)?).ok_or_else(|| {
            ToolFailure::invalid(
                "layer_id",
                wanted,
                &"expected the id of a layer of this map",
            )
        })?;
        reply::json(&page(&map.document, layer, ask.offset)?)
    }
}

#[cfg(test)]
mod tests;
