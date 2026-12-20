//! Os itens do `paint_floor`: forma, traço de pincel e células.

use std::collections::HashSet;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    AreaFill, BrushPath, BrushWidth, CellSet, FloorGeometry, LayerId, Paint, ShapeId, ShapeStroke,
    Softness, StrokeWidth,
};
use daidalos_core::geometry::{CellCoord, ShapeGeometry, WorldRect};
use rmcp::schemars::JsonSchema;
use serde::Deserialize;

use super::paint::PaintSpec;
use super::{point, points};
use crate::mcp::McpPorts;
use crate::mcp::edit_session::Draft;
use crate::mcp::failure::ToolFailure;

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(super) struct Outline {
    paint: PaintSpec,
    /// Cells, above 0 up to 1. Default 0.1.
    width: Option<f32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(tag = "shape", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum FloorItem {
    /// Top left corner and size, in cells.
    Rect {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        fill: Option<PaintSpec>,
        stroke: Option<Outline>,
    },
    /// Center and radii, in cells.
    Ellipse {
        x: f32,
        y: f32,
        radius_x: f32,
        radius_y: f32,
        fill: Option<PaintSpec>,
        stroke: Option<Outline>,
    },
    Polygon {
        /// [x, y] pairs, at least 3.
        points: Vec<[f32; 2]>,
        fill: Option<PaintSpec>,
        stroke: Option<Outline>,
    },
    /// A round brush stroke along the points.
    Brush {
        points: Vec<[f32; 2]>,
        /// Cells, 0.25 to 10.
        width: f32,
        /// Soft edge, 0 to 1. Default 0.
        softness: Option<f32>,
        fill: PaintSpec,
    },
    /// Whole grid cells.
    Cells {
        /// [column, row] pairs; [0, 0] spans x 0..1 and y 0..1.
        cells: Vec<[i32; 2]>,
        fill: PaintSpec,
    },
}

/// Acrescenta o item à camada e devolve o id dele.
pub(super) fn add(
    draft: &mut Draft,
    layer: LayerId,
    item: &FloorItem,
    ports: &McpPorts,
) -> Result<ShapeId, ToolFailure> {
    let id = ports.ids.shape_id();
    let shape = built(id, item, ports)?;
    draft.apply(EditCommand::AddShape { layer, shape })?;
    Ok(id)
}

fn built(id: ShapeId, item: &FloorItem, ports: &McpPorts) -> Result<AreaFill, ToolFailure> {
    match item {
        FloorItem::Brush {
            points: path,
            width,
            softness,
            fill,
        } => {
            let path = brush_path(path, *width, *softness)?;
            painted(id, FloorGeometry::Brush(path), fill, ports)
        }
        FloorItem::Cells { cells, fill } => {
            painted(id, FloorGeometry::Cells(cell_set(cells)?), fill, ports)
        }
        FloorItem::Rect { fill, stroke, .. }
        | FloorItem::Ellipse { fill, stroke, .. }
        | FloorItem::Polygon { fill, stroke, .. } => {
            let geometry = FloorGeometry::Shape(geometry(item)?);
            let fill = fill
                .as_ref()
                .map(|paint| paint.resolve(ports))
                .transpose()?;
            let stroke = stroke
                .as_ref()
                .map(|line| outline(line, ports))
                .transpose()?;
            visible(fill.as_ref(), stroke.as_ref())?;
            Ok(AreaFill::new(id, geometry, fill, stroke))
        }
    }
}

fn painted(
    id: ShapeId,
    geometry: FloorGeometry,
    fill: &PaintSpec,
    ports: &McpPorts,
) -> Result<AreaFill, ToolFailure> {
    Ok(AreaFill::new(
        id,
        geometry,
        Some(fill.resolve(ports)?),
        None,
    ))
}

fn visible(fill: Option<&Paint>, stroke: Option<&ShapeStroke>) -> Result<(), ToolFailure> {
    if fill.is_some() || stroke.is_some() {
        return Ok(());
    }
    Err(ToolFailure::new(
        "the shape would be invisible: expected fill, stroke or both",
    ))
}

fn geometry(item: &FloorItem) -> Result<ShapeGeometry, ToolFailure> {
    let shape = match item {
        FloorItem::Rect {
            x,
            y,
            width,
            height,
            ..
        } => {
            let corner = point([*x, *y])?;
            let far = point([x + width, y + height])?;
            ShapeGeometry::rect(WorldRect::from_corners(corner, far))
        }
        FloorItem::Ellipse {
            x,
            y,
            radius_x,
            radius_y,
            ..
        } => ShapeGeometry::ellipse(point([*x, *y])?, *radius_x, *radius_y),
        FloorItem::Polygon { points: list, .. } => ShapeGeometry::polygon(points(list)?),
        FloorItem::Brush { .. } | FloorItem::Cells { .. } => {
            return Err(ToolFailure::new("brush and cells are not shapes"));
        }
    };
    shape.map_err(|error| ToolFailure::new(error.to_string()))
}

fn outline(line: &Outline, ports: &McpPorts) -> Result<ShapeStroke, ToolFailure> {
    let width = line.width.map(StrokeWidth::new).transpose();
    let width = width.map_err(|error| ToolFailure::new(error.to_string()))?;
    Ok(ShapeStroke {
        paint: line.paint.resolve(ports)?,
        width: width.unwrap_or_default(),
    })
}

/// O traço com as faixas do core; serve à pintura e ao corte.
pub(super) fn brush_path(
    path: &[[f32; 2]],
    width: f32,
    softness: Option<f32>,
) -> Result<BrushPath, ToolFailure> {
    let refused = |error: daidalos_core::document::BrushError| ToolFailure::new(error.to_string());
    let width = BrushWidth::new(width).map_err(refused)?;
    let softness = softness.map(Softness::new).transpose().map_err(refused)?;
    BrushPath::new(points(path)?, width, softness.unwrap_or_default()).map_err(refused)
}

/// As células pedidas, sem repetir, na ordem em que vieram.
fn cell_set(cells: &[[i32; 2]]) -> Result<CellSet, ToolFailure> {
    let mut seen = HashSet::new();
    let unique = cells.iter().filter(|&&cell| seen.insert(cell));
    let unique = unique.map(|&[x, y]| CellCoord::new(x, y)).collect();
    CellSet::new(unique).map_err(|error| ToolFailure::new(error.to_string()))
}
