//! A Borracha em objetos, luzes, áreas e notas: a cada ponto sai só o item de
//! cima sob o cursor, sem levar o grupo. Numa camada de Iluminação a luz (pelo
//! marcador) vem antes da área.
//!
//! `content` é o conteúdo da camada como no começo do arraste: o item já
//! marcado continua por cima, então o de baixo dele fica.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{AreaId, LayerContent, LayerId, LightId, NoteId, ObjectId};
use daidalos_core::geometry::WorldPoint;

use super::{one_step, samples, step_for};
use crate::editor::camera::Camera;
use crate::editor::light_selection::{LightingHit, LightingLayerSelection, LightingPick};
use crate::editor::note_gesture::note_under;
use crate::editor::object_selection::ObjectLayerSelection;

#[cfg(test)]
mod tests;

/// O menor alvo na tela (o marcador da luz), em pixels: o passo das amostras
/// não passa dele.
const SMALLEST_TARGET_PX: f32 = 8.0;

#[derive(Debug, Clone)]
pub(super) struct MarkerEraser {
    content: LayerContent,
    last: WorldPoint,
    marks: Vec<Mark>,
}

/// Um item marcado para sair.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Mark {
    Object(ObjectId),
    Light(LightId),
    Area(AreaId),
    Note(NoteId),
}

impl MarkerEraser {
    pub(super) fn start(camera: Camera, at: WorldPoint, content: &LayerContent) -> Self {
        let mut eraser = Self {
            content: content.clone(),
            last: at,
            marks: Vec::new(),
        };
        eraser.mark(camera, at);
        eraser
    }

    pub(super) fn extend(&mut self, camera: Camera, at: WorldPoint) {
        let from = std::mem::replace(&mut self.last, at);
        for sample in samples(from, at, step_for(camera, at, SMALLEST_TARGET_PX)) {
            self.mark(camera, sample);
        }
    }

    fn mark(&mut self, camera: Camera, at: WorldPoint) {
        if let Some(found) = top_under(&self.content, camera, at)
            && !self.marks.contains(&found)
        {
            self.marks.push(found);
        }
    }

    pub(super) fn command(&self, layer: LayerId) -> Option<EditCommand> {
        let objects = self.marked(|mark| match mark {
            Mark::Object(id) => Some(id),
            _ => None,
        });
        let lights = self.marked(|mark| match mark {
            Mark::Light(id) => Some(id),
            _ => None,
        });
        let areas = self.marked(|mark| match mark {
            Mark::Area(id) => Some(id),
            _ => None,
        });
        let notes = self.marked(|mark| match mark {
            Mark::Note(id) => Some(id),
            _ => None,
        });
        one_step([
            objects.map(|ids| EditCommand::RemoveObjects { layer, ids }),
            lights.map(|ids| EditCommand::RemoveLights { layer, ids }),
            areas.map(|ids| EditCommand::RemoveAreas { layer, ids }),
            notes.map(|ids| EditCommand::RemoveNotes { layer, ids }),
        ])
    }

    /// Os ids de um tipo, na ordem em que foram marcados; nenhum, `None`.
    fn marked<T>(&self, id_of: fn(Mark) -> Option<T>) -> Option<Vec<T>> {
        let ids: Vec<T> = self.marks.iter().copied().filter_map(id_of).collect();
        (!ids.is_empty()).then_some(ids)
    }
}

/// O item de cima de `content` sob `at`; Chão e Paredes têm a borracha própria.
fn top_under(content: &LayerContent, camera: Camera, at: WorldPoint) -> Option<Mark> {
    match content {
        LayerContent::Objects { objects } => {
            let layer = ObjectLayerSelection {
                objects,
                selected: &[],
            };
            layer.top_at(at).map(|object| Mark::Object(object.id))
        }
        LayerContent::Lighting { lights, areas } => {
            let layer = LightingLayerSelection {
                lights,
                areas,
                selected: &LightingPick::default(),
            };
            let hit = layer.hit_at(camera, camera.world_to_screen(at).ok()?)?;
            Some(match hit {
                LightingHit::Light(id) => Mark::Light(id),
                LightingHit::Area(id) => Mark::Area(id),
            })
        }
        LayerContent::Notes { notes } => {
            let screen = camera.world_to_screen(at).ok()?;
            note_under(notes, camera, screen).map(Mark::Note)
        }
        LayerContent::Floor { .. } | LayerContent::Walls { .. } => None,
    }
}
