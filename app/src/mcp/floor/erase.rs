//! A Borracha do chão: tirar itens inteiros ou recortar por onde passa.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{AreaFill, BrushPath, LayerContent, LayerId, MapDocument, ShapeId};
use rmcp::schemars::JsonSchema;
use serde::Deserialize;

use super::items::brush_path;
use super::{FLOOR_LAYER, target_layer};
use crate::mcp::edit_session::{Draft, parse_id};
use crate::mcp::failure::ToolFailure;

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(in crate::mcp) struct EraseFloor {
    /// The map to erase on.
    pub(super) map_id: String,
    /// Applied in order.
    pub(super) operations: Vec<EraseOperation>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(in crate::mcp) enum EraseOperation {
    /// Removes whole items, from any floor layer.
    Remove { shape_ids: Vec<String> },
    /// Clips what the stroke touches in one floor layer.
    Cut {
        /// A floor layer. Default: the first one of the map.
        layer_id: Option<String>,
        /// [x, y] pairs; one point is a single dab.
        points: Vec<[f32; 2]>,
        /// Cells, 0.25 to 10.
        width: f32,
        /// Soft edge, 0 to 1. Default 0.
        softness: Option<f32>,
    },
}

/// Os itens tirados e recortados pela chamada.
#[derive(Debug, Default)]
pub(super) struct Erased {
    pub(super) removed: Vec<ShapeId>,
    pub(super) cut: Vec<ShapeId>,
}

pub(super) fn apply(
    draft: &mut Draft,
    operation: &EraseOperation,
    erased: &mut Erased,
) -> Result<(), ToolFailure> {
    match operation {
        EraseOperation::Remove { shape_ids } => shape_ids
            .iter()
            .try_for_each(|text| remove(draft, text, erased)),
        EraseOperation::Cut {
            layer_id,
            points,
            width,
            softness,
        } => {
            let path = brush_path(points, *width, *softness)?;
            let layer = target_layer(draft.document(), layer_id.as_deref(), FLOOR_LAYER)?;
            cut(draft, layer, &path, erased)
        }
    }
}

fn remove(draft: &mut Draft, text: &str, erased: &mut Erased) -> Result<(), ToolFailure> {
    let id = ShapeId::from_uuid(parse_id("shape_id", text)?);
    let layer = holder(draft.document(), id).ok_or_else(|| {
        let reason = "not found, expected the id of a floor item (see get_map)";
        ToolFailure::invalid("shape_id", &text, &reason)
    })?;
    draft.apply(EditCommand::RemoveShapes {
        layer,
        ids: vec![id],
    })?;
    erased.removed.push(id);
    Ok(())
}

fn holder(document: &MapDocument, id: ShapeId) -> Option<LayerId> {
    let holds = document
        .layers()
        .iter()
        .find(|layer| layer.shapes().iter().any(|shape| shape.id() == id));
    holds.map(daidalos_core::document::Layer::id)
}

fn cut(
    draft: &mut Draft,
    id: LayerId,
    path: &BrushPath,
    erased: &mut Erased,
) -> Result<(), ToolFailure> {
    let layer = draft.document().layer(id);
    let layer = layer.filter(|layer| matches!(layer.content(), LayerContent::Floor { .. }));
    let Some(layer) = layer else {
        let reason = "expected the id of a floor layer of this map";
        return Err(ToolFailure::invalid("layer_id", &id.to_string(), &reason));
    };
    let touched = layer.shapes().iter().filter(|item| item.touched_by(path));
    let shapes: Vec<_> = touched.map(|item| item.erased(path.clone())).collect();
    if shapes.is_empty() {
        return Ok(());
    }
    erased.cut.extend(shapes.iter().map(AreaFill::id));
    draft.apply(EditCommand::ReplaceShapes { layer: id, shapes })
}
