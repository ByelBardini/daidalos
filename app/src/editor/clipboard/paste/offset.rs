//! Quanto o conjunto se desloca, pela caixa que o envolve.

use daidalos_core::document::{AreaFill, LightArea, PlacedObject, PointLight, Wall};
use daidalos_core::geometry::{WorldPoint, WorldRect};

use super::{Clipboard, PasteRefusal, Placement};

/// A meia célula a que o snap arredonda o deslocamento.
const SNAP_STEP: f32 = 0.5;

pub(super) fn delta(
    clipboard: &Clipboard,
    placement: Placement,
) -> Result<(f32, f32), PasteRefusal> {
    let (at, snap) = match placement {
        Placement::Offset(dx, dy) => return Ok((dx, dy)),
        Placement::Centered { at, snap } => (at, snap),
    };
    let center = bounds(clipboard).ok_or(PasteRefusal::Nothing)?.center();
    let step = |raw: f32| {
        if snap {
            (raw / SNAP_STEP).round() * SNAP_STEP
        } else {
            raw
        }
    };
    Ok((step(at.x() - center.x()), step(at.y() - center.y())))
}

fn bounds(clipboard: &Clipboard) -> Option<WorldRect> {
    let dot = |point: WorldPoint| WorldRect::from_corners(point, point);
    let boxes: Vec<WorldRect> = match clipboard {
        Clipboard::Empty | Clipboard::Opening { .. } => Vec::new(),
        Clipboard::Objects(objects) => objects.iter().map(PlacedObject::bounds).collect(),
        Clipboard::Shapes(shapes) => shapes.iter().map(AreaFill::bounds).collect(),
        Clipboard::Walls(walls) => {
            let points = walls.iter().flat_map(Wall::points);
            points.map(|&point| dot(point)).collect()
        }
        Clipboard::Lighting { lights, areas } => {
            let lights = lights.iter().map(|light: &PointLight| dot(light.position));
            let areas = areas.iter().map(|area: &LightArea| area.geometry.bounds());
            lights.chain(areas).collect()
        }
        Clipboard::Note(note) => vec![dot(note.position)],
    };
    boxes.into_iter().reduce(WorldRect::union)
}
