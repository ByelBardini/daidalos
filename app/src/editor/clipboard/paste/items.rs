//! As cópias com ids e grupos novos e o comando que as põe na camada.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    AreaFill, LayerId, LightArea, Note, Opening, PlacedObject, PointLight, Wall,
};
use daidalos_core::geometry::WorldPoint;

use super::{Clipboard, PasteRefusal, PasteSelection, WallSelection};
use crate::editor::clipboard::regrouped;
use crate::editor::light_selection::LightingPick;
use crate::services::IdSource;

type Added = (EditCommand, PasteSelection);

/// Os itens de `clipboard` deslocados de `delta`; um item fora do mundo recusa
/// todos.
pub(super) fn added(
    clipboard: &Clipboard,
    layer: LayerId,
    delta: (f32, f32),
    ids: &dyn IdSource,
) -> Result<Added, PasteRefusal> {
    match clipboard {
        Clipboard::Empty | Clipboard::Opening { .. } => Err(PasteRefusal::Nothing),
        Clipboard::Objects(old) => objects(old, layer, delta, ids),
        Clipboard::Shapes(old) => shapes(old, layer, delta, ids),
        Clipboard::Walls(old) => walls(old, layer, delta, ids),
        Clipboard::Lighting { lights, areas } => lighting((lights, areas), layer, delta, ids),
        Clipboard::Note(old) => note(old, layer, delta, ids),
    }
}

fn moved(point: WorldPoint, (dx, dy): (f32, f32)) -> Result<WorldPoint, PasteRefusal> {
    point.offset(dx, dy).map_err(|_| PasteRefusal::OutOfWorld)
}

/// Um comando só; vários viram um `Batch` (um passo de undo).
fn one_step(mut commands: Vec<EditCommand>) -> EditCommand {
    match commands.pop() {
        Some(only) if commands.is_empty() => only,
        last => EditCommand::Batch(commands.into_iter().chain(last).collect()),
    }
}

fn objects(
    old: &[PlacedObject],
    layer: LayerId,
    delta: (f32, f32),
    ids: &dyn IdSource,
) -> Result<Added, PasteRefusal> {
    let groups: Vec<_> = old.iter().map(|object| object.group).collect();
    let objects = old
        .iter()
        .zip(regrouped(&groups, ids))
        .map(|(object, group)| {
            Ok(PlacedObject {
                id: ids.object_id(),
                position: moved(object.position, delta)?,
                group,
                ..object.clone()
            })
        })
        .collect::<Result<Vec<_>, PasteRefusal>>()?;
    let select = PasteSelection::Objects(objects.iter().map(|object| object.id).collect());
    Ok((EditCommand::AddObjects { layer, objects }, select))
}

fn shapes(
    old: &[AreaFill],
    layer: LayerId,
    delta: (f32, f32),
    ids: &dyn IdSource,
) -> Result<Added, PasteRefusal> {
    let groups: Vec<_> = old.iter().map(AreaFill::group).collect();
    let shapes = old
        .iter()
        .zip(regrouped(&groups, ids))
        .map(|(shape, group)| Ok(shape_copy(shape, delta, ids)?.with_group(group)))
        .collect::<Result<Vec<_>, PasteRefusal>>()?;
    let select = PasteSelection::Shapes(shapes.iter().map(AreaFill::id).collect());
    let commands = shapes
        .into_iter()
        .map(|shape| EditCommand::AddShape { layer, shape })
        .collect();
    Ok((one_step(commands), select))
}

/// A forma movida, com os recortes, sob um id novo.
fn shape_copy(
    shape: &AreaFill,
    (dx, dy): (f32, f32),
    ids: &dyn IdSource,
) -> Result<AreaFill, PasteRefusal> {
    // Só formas são copiadas: traço e célula ficam fora da seleção.
    let geometry = shape.geometry().shape().ok_or(PasteRefusal::Nothing)?;
    let geometry = geometry.translated(dx, dy);
    let geometry = geometry.map_err(|_| PasteRefusal::OutOfWorld)?;
    let moved = shape.moved_to(geometry);
    let moved = moved.map_err(|_| PasteRefusal::OutOfWorld)?;
    let fresh = AreaFill::new(
        ids.shape_id(),
        moved.geometry().clone(),
        moved.fill().cloned(),
        moved.stroke().cloned(),
    );
    let cuts = moved.erasures().iter().cloned();
    Ok(cuts.fold(fresh, |fill, cut| fill.erased(cut)))
}

fn walls(
    old: &[Wall],
    layer: LayerId,
    delta: (f32, f32),
    ids: &dyn IdSource,
) -> Result<Added, PasteRefusal> {
    let groups: Vec<_> = old.iter().map(Wall::group).collect();
    let walls = old
        .iter()
        .zip(regrouped(&groups, ids))
        .map(|(wall, group)| Ok(wall_copy(wall, delta, ids)?.with_group(group)))
        .collect::<Result<Vec<_>, PasteRefusal>>()?;
    let select = PasteSelection::Walls(WallSelection {
        walls: walls.iter().map(Wall::id).collect(),
        openings: Vec::new(),
    });
    let commands = walls
        .into_iter()
        .map(|wall| EditCommand::AddWall { layer, wall })
        .collect();
    Ok((one_step(commands), select))
}

/// A parede movida, com ids novos nela e nas aberturas.
fn wall_copy(wall: &Wall, delta: (f32, f32), ids: &dyn IdSource) -> Result<Wall, PasteRefusal> {
    let points = wall.points().iter();
    let points = points
        .map(|&point| moved(point, delta))
        .collect::<Result<_, _>>()?;
    let openings = wall.openings().iter().map(|opening| Opening {
        id: ids.opening_id(),
        ..opening.clone()
    });
    Wall::new(
        ids.wall_id(),
        points,
        wall.is_closed(),
        wall.thickness(),
        wall.paint().clone(),
        openings.collect(),
    )
    .map_err(|_| PasteRefusal::OutOfWorld)
}

fn lighting(
    (old_lights, old_areas): (&[PointLight], &[LightArea]),
    layer: LayerId,
    delta: (f32, f32),
    ids: &dyn IdSource,
) -> Result<Added, PasteRefusal> {
    let lights = old_lights
        .iter()
        .map(|light| {
            Ok(PointLight {
                id: ids.light_id(),
                position: moved(light.position, delta)?,
                source: light.source,
            })
        })
        .collect::<Result<Vec<_>, PasteRefusal>>()?;
    let areas = old_areas
        .iter()
        .map(|area| {
            let geometry = area.geometry.translated(delta.0, delta.1);
            Ok(LightArea {
                id: ids.area_id(),
                geometry: geometry.map_err(|_| PasteRefusal::OutOfWorld)?,
                effect: area.effect,
            })
        })
        .collect::<Result<Vec<_>, PasteRefusal>>()?;
    let select = PasteSelection::Lighting(LightingPick {
        lights: lights.iter().map(|light| light.id).collect(),
        areas: areas.iter().map(|area| area.id).collect(),
    });
    let lights = (!lights.is_empty()).then_some(EditCommand::AddLights { layer, lights });
    let areas = (!areas.is_empty()).then_some(EditCommand::AddAreas { layer, areas });
    Ok((one_step(lights.into_iter().chain(areas).collect()), select))
}

fn note(
    old: &Note,
    layer: LayerId,
    delta: (f32, f32),
    ids: &dyn IdSource,
) -> Result<Added, PasteRefusal> {
    let note = Note {
        id: ids.note_id(),
        position: moved(old.position, delta)?,
        ..old.clone()
    };
    let select = PasteSelection::Note(note.id);
    let command = EditCommand::AddNotes {
        layer,
        notes: vec![note],
    };
    Ok((command, select))
}
