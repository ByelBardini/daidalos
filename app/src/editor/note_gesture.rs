//! O gesto sobre os pinos de nota, sem UI: que pino está sob o cursor, o
//! arraste que o move e os comandos que criam e apagam a nota. O alcance é o
//! do quadrado do pino, em pixels de tela, então não muda com o zoom.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{Color, LayerId, Note, NoteIcon, NoteId, NoteText};
use daidalos_core::geometry::{WorldError, WorldPoint};

use crate::editor::camera::{Camera, ScreenPoint};
use crate::editor::selection_gesture::moved_delta;
use crate::editor::tool::EditorTool;

#[cfg(test)]
mod tests;

/// Lado do pino, em pixels de tela (não escala com o zoom).
pub(crate) const PIN_SIZE_PX: f32 = 30.0;
pub(crate) const PIN_HALF_PX: f32 = PIN_SIZE_PX / 2.0;

/// Até aqui o aperto é um clique; passando disso, um arraste.
const DRAG_THRESHOLD_PX: f32 = 3.0;

const NEW_NOTE_COLOR: Color = Color::rgb(0xd8, 0xb2, 0x5a);

/// A nota como nasce do clique: sem texto, com o ícone de nota.
pub(crate) fn new_note(id: NoteId, position: WorldPoint) -> Note {
    Note {
        id,
        position,
        text: NoteText::default(),
        icon: NoteIcon::Note,
        color: NEW_NOTE_COLOR,
    }
}

/// O pino de `notes` (de baixo para cima) sob `at`; sobrepostos, o de cima.
pub(crate) fn note_under(notes: &[Note], camera: Camera, at: ScreenPoint) -> Option<NoteId> {
    let covers = |note: &&Note| {
        let center = camera.world_to_screen(note.position);
        center.is_ok_and(|center| {
            (center.x() - at.x()).abs() <= PIN_HALF_PX && (center.y() - at.y()).abs() <= PIN_HALF_PX
        })
    };
    notes.iter().rev().find(covers).map(|note| note.id)
}

/// O comando que apaga a nota selecionada; sem seleção, `None`.
pub(crate) fn remove_note(layer: LayerId, selected: Option<NoteId>) -> Option<EditCommand> {
    let ids = vec![selected?];
    Some(EditCommand::RemoveNotes { layer, ids })
}

/// Se a seleção sobrevive à ferramenta `tool` numa camada que aceita edição.
/// A de nota vale na Selecionar e na Nota, mas não atravessa a troca entre
/// elas (`switched`); as outras são só da Selecionar.
pub(crate) fn keeps_selection(tool: EditorTool, switched: bool, note: bool) -> bool {
    if note {
        return !switched && matches!(tool, EditorTool::Select | EditorTool::Note);
    }
    tool == EditorTool::Select
}

/// Um pino apertado: onde o botão desceu, a revisão do documento naquela hora
/// e, depois de passar do limiar, o deslocamento em células.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct NoteGesture {
    id: NoteId,
    pressed: ScreenPoint,
    start: WorldPoint,
    revision: u64,
    delta: Option<(f32, f32)>,
}

impl NoteGesture {
    /// O botão desceu em `at`; `None` fora de todo pino de `notes`.
    pub(crate) fn press(
        notes: &[Note],
        camera: Camera,
        at: ScreenPoint,
        revision: u64,
    ) -> Option<Self> {
        let id = note_under(notes, camera, at)?;
        let start = camera.screen_to_world(at).ok()?;
        Some(Self {
            id,
            pressed: at,
            start,
            revision,
            delta: None,
        })
    }

    /// O pino apertado.
    pub(crate) const fn id(&self) -> NoteId {
        self.id
    }

    /// O cursor foi a `at`. Antes de passar do limiar, nada se move.
    ///
    /// # Errors
    ///
    /// [`WorldError`] quando o deslocamento sai do mundo; o gesto fica como estava.
    pub(crate) fn drag(
        &mut self,
        camera: Camera,
        at: ScreenPoint,
        snap: bool,
    ) -> Result<(), WorldError> {
        let travelled = (at.x() - self.pressed.x()).hypot(at.y() - self.pressed.y());
        if !self.is_dragging() && travelled <= DRAG_THRESHOLD_PX {
            return Ok(());
        }
        let Ok(point) = camera.screen_to_world(at) else {
            return Ok(());
        };
        self.delta = Some(moved_delta(self.start, point, snap)?);
        Ok(())
    }

    /// Se o aperto já virou arraste.
    pub(crate) const fn is_dragging(&self) -> bool {
        self.delta.is_some()
    }

    /// A nota onde o arraste a deixa. `None` sem deslocamento, com a nota fora
    /// de `notes` ou com o documento já mudado (desfazer no meio desiste).
    pub(crate) fn moved(&self, notes: &[Note], revision: u64) -> Option<Note> {
        let (dx, dy) = self.delta.filter(|&delta| delta != (0.0, 0.0))?;
        if revision != self.revision {
            return None;
        }
        let note = notes.iter().find(|note| note.id == self.id)?;
        let position = WorldPoint::new(note.position.x() + dx, note.position.y() + dy).ok()?;
        Some(Note {
            position,
            ..note.clone()
        })
    }
}
