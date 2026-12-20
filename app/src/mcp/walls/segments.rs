//! `edit_walls`: as polilinhas das paredes.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{LayerId, MapDocument, Wall, WallId, WallThickness};
use rmcp::schemars::JsonSchema;
use serde::Deserialize;

use super::WALLS_LAYER;
use crate::editor::frame::WallStyle;
use crate::mcp::McpPorts;
use crate::mcp::edit_session::{Draft, parse_id};
use crate::mcp::failure::ToolFailure;
use crate::mcp::floor::{PaintSpec, points, target_layer};

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(in crate::mcp) struct EditWalls {
    /// The map to edit.
    pub(super) map_id: String,
    /// Applied in order.
    pub(super) operations: Vec<WallOperation>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(in crate::mcp) enum WallOperation {
    Add {
        /// A walls layer. Default: the first one of the map.
        layer_id: Option<String>,
        /// [x, y] pairs: at least 2, or 3 when closed.
        points: Vec<[f32; 2]>,
        /// Links the last point back to the first. Default false.
        #[serde(default)]
        closed: bool,
        /// Cells, above 0 up to 1. Default 0.2.
        thickness: Option<f32>,
        /// Default: the editor's dark stone color.
        paint: Option<PaintSpec>,
    },
    /// Only the fields given change.
    Change {
        wall_id: String,
        points: Option<Vec<[f32; 2]>>,
        closed: Option<bool>,
        thickness: Option<f32>,
        paint: Option<PaintSpec>,
    },
    Remove {
        wall_id: String,
    },
}

/// Aplica a operação; devolve o id da parede criada, se criou uma.
pub(super) fn apply(
    draft: &mut Draft,
    operation: &WallOperation,
    ports: &McpPorts,
) -> Result<Option<WallId>, ToolFailure> {
    match operation {
        WallOperation::Add { layer_id, .. } => {
            let layer = target_layer(draft.document(), layer_id.as_deref(), WALLS_LAYER)?;
            let wall = added(operation, ports)?;
            let id = wall.id();
            draft.apply(EditCommand::AddWall { layer, wall })?;
            return Ok(Some(id));
        }
        WallOperation::Change { wall_id, .. } => {
            let (layer, old) = found(draft.document(), wall_id)?;
            let walls = vec![changed(&old, operation, ports)?];
            draft.apply(EditCommand::ReplaceWalls { layer, walls })?;
        }
        WallOperation::Remove { wall_id } => {
            let (layer, old) = found(draft.document(), wall_id)?;
            let ids = vec![old.id()];
            draft.apply(EditCommand::RemoveWalls { layer, ids })?;
        }
    }
    Ok(None)
}

fn refused(error: impl std::fmt::Display) -> ToolFailure {
    ToolFailure::new(error.to_string())
}

fn thickness_of(value: Option<f32>) -> Result<Option<WallThickness>, ToolFailure> {
    value.map(WallThickness::new).transpose().map_err(refused)
}

fn added(operation: &WallOperation, ports: &McpPorts) -> Result<Wall, ToolFailure> {
    let WallOperation::Add {
        points: list,
        closed,
        thickness,
        paint,
        ..
    } = operation
    else {
        return Err(refused("expected an add operation"));
    };
    let style = WallStyle::default();
    let paint = paint.as_ref().map(|paint| paint.resolve(ports));
    Wall::new(
        ports.ids.wall_id(),
        points(list)?,
        *closed,
        thickness_of(*thickness)?.unwrap_or(style.thickness),
        paint.transpose()?.unwrap_or(style.paint),
        Vec::new(),
    )
    .map_err(refused)
}

/// A parede com os campos pedidos; portas e janelas ficam nos mesmos segmentos
/// e a construtora recusa as que deixarem de caber.
fn changed(old: &Wall, operation: &WallOperation, ports: &McpPorts) -> Result<Wall, ToolFailure> {
    let WallOperation::Change {
        points: list,
        closed,
        thickness,
        paint,
        ..
    } = operation
    else {
        return Err(refused("expected a change operation"));
    };
    let list = list.as_deref().map(points).transpose()?;
    let paint = paint.as_ref().map(|paint| paint.resolve(ports));
    let wall = Wall::new(
        old.id(),
        list.unwrap_or_else(|| old.points().to_vec()),
        closed.unwrap_or_else(|| old.is_closed()),
        thickness_of(*thickness)?.unwrap_or_else(|| old.thickness()),
        paint.transpose()?.unwrap_or_else(|| old.paint().clone()),
        old.openings().to_vec(),
    )
    .map_err(refused)?;
    Ok(wall.with_group(old.group()))
}

fn found(document: &MapDocument, text: &str) -> Result<(LayerId, Wall), ToolFailure> {
    let id = WallId::from_uuid(parse_id("wall_id", text)?);
    let found = document.layers().iter().find_map(|layer| {
        let wall = layer.walls().iter().find(|wall| wall.id() == id)?;
        Some((layer.id(), wall.clone()))
    });
    found.ok_or_else(|| {
        let reason = "not found, expected the id of a wall of this map (see get_map)";
        ToolFailure::invalid("wall_id", &text, &reason)
    })
}
