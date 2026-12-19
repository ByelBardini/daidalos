use daidalos_core::commands::EditCommand;
use daidalos_core::document::{AreaFill, Layer, LayerId, Opening, Wall};

use super::{Clipboard, CopyRefusal};
use crate::editor::light_selection::{LightingAction, LightingLayerSelection};
use crate::editor::map_editing::MapEditing;
use crate::editor::note_gesture::remove_note;
use crate::editor::object_selection::{ObjectAction, ObjectLayerSelection};
use crate::editor::selection_gesture::remove_selected;
use crate::editor::wall_selection::{WallSelection, remove_wall_selection};

/// A seleção como dados; `None` sem seleção.
///
/// # Errors
///
/// [`CopyRefusal::ManyOpenings`].
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::clipboard::copy;
/// use daidalos_app::editor::map_editing::MapEditing;
/// use daidalos_core::document::{DocumentName, MapDocument};
///
/// let editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?));
/// assert_eq!(copy(&editing), Ok(None));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn copy(editing: &MapEditing) -> Result<Option<Clipboard>, CopyRefusal> {
    if !editing.wall_selection().is_empty() {
        return walls(editing).map(Some);
    }
    let found = shapes(editing)
        .or_else(|| objects(editing))
        .or_else(|| lighting(editing))
        .or_else(|| note(editing));
    Ok(found)
}

/// O que [`copy`] devolve e o comando que apaga o copiado.
///
/// # Errors
///
/// [`CopyRefusal::ManyOpenings`].
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::clipboard::cut;
/// use daidalos_app::editor::map_editing::MapEditing;
/// use daidalos_core::document::{DocumentName, MapDocument};
///
/// let editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?));
/// assert_eq!(cut(&editing), Ok(None));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn cut(editing: &MapEditing) -> Result<Option<(Clipboard, EditCommand)>, CopyRefusal> {
    let Some(clipboard) = copy(editing)? else {
        return Ok(None);
    };
    let layer = editing.active_layer();
    let command = layer.and_then(|layer| removal(editing, layer, &clipboard));
    Ok(command.map(|command| (clipboard, command)))
}

/// Apaga só o que `clipboard` levou: a abertura solta de outra parede fica.
fn removal(editing: &MapEditing, layer: LayerId, clipboard: &Clipboard) -> Option<EditCommand> {
    let selected = editing.wall_selection();
    match clipboard {
        Clipboard::Empty => None,
        Clipboard::Shapes(_) => remove_selected(layer, editing.selection()),
        Clipboard::Walls(_) => {
            let walls = WallSelection {
                walls: selected.walls.clone(),
                openings: Vec::new(),
            };
            remove_wall_selection(layer, editing.active_walls(), &walls)
        }
        Clipboard::Opening { .. } => remove_wall_selection(layer, editing.active_walls(), selected),
        Clipboard::Objects(_) => {
            let objects = ObjectLayerSelection {
                objects: editing.active_objects(),
                selected: editing.object_selection(),
            };
            let edit = ObjectAction::Delete.edit(layer, objects, None);
            edit.map(|edit| edit.command)
        }
        Clipboard::Lighting { .. } => {
            let lighting = LightingLayerSelection {
                lights: editing.active_lights(),
                areas: editing.active_areas(),
                selected: editing.lighting_selection(),
            };
            let edit = LightingAction::Delete.edit(layer, lighting, None);
            edit.map(|(command, _)| command)
        }
        Clipboard::Note(_) => remove_note(layer, editing.note_selection()),
    }
}

/// As paredes inteiras; sem parede escolhida, a única abertura.
fn walls(editing: &MapEditing) -> Result<Clipboard, CopyRefusal> {
    let selected = editing.wall_selection();
    let walls: Vec<Wall> = editing
        .active_walls()
        .iter()
        .filter(|wall| selected.walls.contains(&wall.id()))
        .cloned()
        .collect();
    if !walls.is_empty() {
        return Ok(Clipboard::Walls(walls));
    }
    let openings: Vec<&Opening> = editing
        .active_walls()
        .iter()
        .flat_map(Wall::openings)
        .filter(|opening| selected.openings.contains(&opening.id))
        .collect();
    match openings.as_slice() {
        [only] => Ok(Clipboard::Opening {
            kind: only.kind,
            width: only.width,
            sprite: only.sprite,
            open: only.open,
            flip_x: only.flip_x,
            flip_y: only.flip_y,
        }),
        more => Err(CopyRefusal::ManyOpenings { count: more.len() }),
    }
}

fn shapes(editing: &MapEditing) -> Option<Clipboard> {
    let layer = editing.document().layer(editing.active_layer()?)?;
    let chosen: Vec<AreaFill> = Layer::shapes(layer)
        .iter()
        .filter(|shape| editing.selection().contains(&shape.id()))
        .cloned()
        .collect();
    (!chosen.is_empty()).then_some(Clipboard::Shapes(chosen))
}

fn objects(editing: &MapEditing) -> Option<Clipboard> {
    let chosen: Vec<_> = editing
        .active_objects()
        .iter()
        .filter(|object| editing.object_selection().contains(&object.id))
        .cloned()
        .collect();
    (!chosen.is_empty()).then_some(Clipboard::Objects(chosen))
}

fn lighting(editing: &MapEditing) -> Option<Clipboard> {
    let pick = editing.lighting_selection();
    if pick.is_empty() {
        return None;
    }
    let lights = editing.active_lights().iter();
    let areas = editing.active_areas().iter();
    Some(Clipboard::Lighting {
        lights: lights
            .filter(|light| pick.lights.contains(&light.id))
            .copied()
            .collect(),
        areas: areas
            .filter(|area| pick.areas.contains(&area.id))
            .cloned()
            .collect(),
    })
}

fn note(editing: &MapEditing) -> Option<Clipboard> {
    let id = editing.note_selection()?;
    let found = editing.active_notes().iter().find(|note| note.id == id);
    found.cloned().map(Clipboard::Note)
}
