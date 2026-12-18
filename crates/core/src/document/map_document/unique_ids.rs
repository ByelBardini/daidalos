//! Os comandos acham camada, forma, parede, objeto, luz e área pelo id: id
//! repetido tornaria a edição ambígua, então o documento que o tem não abre.

use std::collections::HashSet;

use super::MapDocumentError;
use crate::document::{AreaId, LightId, Note, NoteId};
use crate::document::{Layer, ObjectId, OpeningId, PlacedObject, ShapeId, Wall, WallId};

#[derive(Default)]
struct SeenIds {
    shapes: HashSet<ShapeId>,
    walls: HashSet<WallId>,
    openings: HashSet<OpeningId>,
    objects: HashSet<ObjectId>,
    lights: HashSet<LightId>,
    areas: HashSet<AreaId>,
    notes: HashSet<NoteId>,
}

pub(super) fn check_unique_ids(layers: &[Layer]) -> Result<(), MapDocumentError> {
    let mut layer_ids = HashSet::new();
    let mut seen = SeenIds::default();
    for layer in layers {
        if !layer_ids.insert(layer.id()) {
            return Err(MapDocumentError::DuplicateLayerId { id: layer.id() });
        }
        seen.check_shapes(layer)?;
        seen.check_walls(layer.walls())?;
        seen.check_objects(layer.objects())?;
        seen.check_lighting(layer)?;
        seen.check_notes(layer.notes())?;
    }
    Ok(())
}

impl SeenIds {
    fn check_shapes(&mut self, layer: &Layer) -> Result<(), MapDocumentError> {
        let mut shapes = layer.shapes().iter();
        match shapes.find(|shape| !self.shapes.insert(shape.id())) {
            Some(shape) => Err(MapDocumentError::DuplicateShapeId { id: shape.id() }),
            None => Ok(()),
        }
    }

    fn check_walls(&mut self, walls: &[Wall]) -> Result<(), MapDocumentError> {
        for wall in walls {
            if !self.walls.insert(wall.id()) {
                return Err(MapDocumentError::DuplicateWallId { id: wall.id() });
            }
            let mut openings = wall.openings().iter();
            if let Some(opening) = openings.find(|opening| !self.openings.insert(opening.id)) {
                return Err(MapDocumentError::DuplicateOpeningId { id: opening.id });
            }
        }
        Ok(())
    }

    fn check_objects(&mut self, objects: &[PlacedObject]) -> Result<(), MapDocumentError> {
        let mut objects = objects.iter();
        match objects.find(|object| !self.objects.insert(object.id)) {
            Some(object) => Err(MapDocumentError::DuplicateObjectId { id: object.id }),
            None => Ok(()),
        }
    }

    fn check_notes(&mut self, notes: &[Note]) -> Result<(), MapDocumentError> {
        let mut notes = notes.iter();
        match notes.find(|note| !self.notes.insert(note.id)) {
            Some(note) => Err(MapDocumentError::DuplicateNoteId { id: note.id }),
            None => Ok(()),
        }
    }

    fn check_lighting(&mut self, layer: &Layer) -> Result<(), MapDocumentError> {
        let mut lights = layer.lights().iter();
        if let Some(light) = lights.find(|light| !self.lights.insert(light.id)) {
            return Err(MapDocumentError::DuplicateLightId { id: light.id });
        }
        let mut areas = layer.areas().iter();
        match areas.find(|area| !self.areas.insert(area.id)) {
            Some(area) => Err(MapDocumentError::DuplicateAreaId { id: area.id }),
            None => Ok(()),
        }
    }
}
