//! As operações de nota. Pôr, tirar, devolver e trocar são as de
//! `lighting_commands`, sobre o mesmo trait; só o reordenar é daqui.

use uuid::Uuid;

use super::lighting_commands::{LightingItem, editable_mut, item_indices};
use super::{CommandError, EditCommand};
use crate::document::{Layer, LayerId, MapDocument, Note, NoteId};

impl LightingItem for Note {
    type Id = NoteId;

    const LAYER_KIND: &'static str = "notes";

    fn id(&self) -> NoteId {
        self.id
    }

    fn all(layer: &Layer) -> &[Self] {
        layer.notes()
    }

    fn all_mut(layer: &mut Layer) -> Option<&mut Vec<Self>> {
        layer.notes_mut()
    }

    fn uuid(id: NoteId) -> Uuid {
        id.as_uuid()
    }

    fn not_found(id: NoteId) -> CommandError {
        CommandError::NoteNotFound { id }
    }

    fn removal(layer: LayerId, ids: Vec<NoteId>) -> EditCommand {
        EditCommand::RemoveNotes { layer, ids }
    }

    fn restoring(layer: LayerId, notes: Vec<(usize, Self)>) -> EditCommand {
        EditCommand::RestoreNotes { layer, notes }
    }

    fn replacing(layer: LayerId, notes: Vec<Self>) -> EditCommand {
        EditCommand::ReplaceNotes { layer, notes }
    }
}

pub(super) fn move_note(
    document: &mut MapDocument,
    layer: LayerId,
    id: NoteId,
    to_index: usize,
) -> Result<EditCommand, CommandError> {
    let notes = editable_mut::<Note>(document, layer)?;
    let from_index = item_indices(notes, &[id])?[0];
    let last = notes.len() - 1;
    if to_index > last {
        return Err(CommandError::IndexOutOfRange {
            index: to_index,
            len: last,
        });
    }
    let note = notes.remove(from_index);
    notes.insert(to_index, note);
    Ok(EditCommand::MoveNote {
        layer,
        id,
        to_index: from_index,
    })
}

#[cfg(test)]
mod tests;
