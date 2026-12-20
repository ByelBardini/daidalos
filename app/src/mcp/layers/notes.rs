//! `edit_notes`: os pinos do mestre.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    Color, LayerContent, LayerId, MapDocument, Note, NoteIcon, NoteId, NoteText,
};
use daidalos_core::geometry::WorldPoint;
use rmcp::schemars::JsonSchema;
use serde::Deserialize;

use crate::mcp::edit_session::{Draft, layer_id, parse_id};
use crate::mcp::failure::ToolFailure;
use crate::services::IdSource;

/// A cor do pino novo, a mesma do editor (`editor/note_gesture.rs`).
const NEW_NOTE_COLOR: Color = Color::rgb(0xd8, 0xb2, 0x5a);

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(in crate::mcp) struct EditNotes {
    /// The map to edit.
    pub(super) map_id: String,
    /// Applied in order.
    pub(super) operations: Vec<NoteOperation>,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "lowercase")]
pub(in crate::mcp) enum Icon {
    Note,
    Danger,
    Treasure,
    Enemy,
    Secret,
    Key,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(in crate::mcp) enum NoteOperation {
    Add {
        /// A notes layer. Default: the first one of the map.
        layer_id: Option<String>,
        x: f32,
        y: f32,
        /// Up to 2000 characters.
        text: Option<String>,
        icon: Option<Icon>,
        /// "#rrggbb".
        color: Option<String>,
    },
    Change {
        note_id: String,
        text: Option<String>,
        icon: Option<Icon>,
        color: Option<String>,
    },
    /// Moves the pin on the map (x and y) and/or in the layer's list (index),
    /// which changes its number.
    Move {
        note_id: String,
        x: Option<f32>,
        y: Option<f32>,
        index: Option<usize>,
    },
    Remove {
        note_id: String,
    },
}

/// Aplica a operação; devolve o id da nota criada, se criou uma.
pub(super) fn apply(
    draft: &mut Draft,
    operation: &NoteOperation,
    ids: &dyn IdSource,
) -> Result<Option<NoteId>, ToolFailure> {
    match operation {
        NoteOperation::Add {
            layer_id: layer,
            x,
            y,
            text,
            icon,
            color,
        } => {
            let layer = notes_layer(draft.document(), layer.as_deref())?;
            let blank = Note {
                id: ids.note_id(),
                position: point(*x, *y)?,
                text: NoteText::default(),
                icon: NoteIcon::Note,
                color: NEW_NOTE_COLOR,
            };
            let note = dressed(blank, text.as_deref(), *icon, color.as_deref())?;
            let id = note.id;
            draft.apply(EditCommand::AddNotes {
                layer,
                notes: vec![note],
            })?;
            return Ok(Some(id));
        }
        NoteOperation::Change {
            note_id,
            text,
            icon,
            color,
        } => {
            let (layer, note) = found(draft.document(), note_id)?;
            let note = dressed(note, text.as_deref(), *icon, color.as_deref())?;
            draft.apply(EditCommand::ReplaceNotes {
                layer,
                notes: vec![note],
            })?;
        }
        NoteOperation::Move {
            note_id,
            x,
            y,
            index,
        } => shift(draft, note_id, (*x, *y), *index)?,
        NoteOperation::Remove { note_id } => {
            let (layer, note) = found(draft.document(), note_id)?;
            draft.apply(EditCommand::RemoveNotes {
                layer,
                ids: vec![note.id],
            })?;
        }
    }
    Ok(None)
}

fn shift(
    draft: &mut Draft,
    note_id: &str,
    (x, y): (Option<f32>, Option<f32>),
    index: Option<usize>,
) -> Result<(), ToolFailure> {
    let (layer, mut note) = found(draft.document(), note_id)?;
    if x.is_none() && y.is_none() && index.is_none() {
        return Err(ToolFailure::invalid(
            "move",
            &note_id,
            &"expected x, y or index",
        ));
    }
    let id = note.id;
    if x.is_some() || y.is_some() {
        let x = x.unwrap_or_else(|| note.position.x());
        note.position = point(x, y.unwrap_or_else(|| note.position.y()))?;
        draft.apply(EditCommand::ReplaceNotes {
            layer,
            notes: vec![note],
        })?;
    }
    if let Some(to_index) = index {
        draft.apply(EditCommand::MoveNote {
            layer,
            id,
            to_index,
        })?;
    }
    Ok(())
}

fn notes_layer(document: &MapDocument, wanted: Option<&str>) -> Result<LayerId, ToolFailure> {
    if let Some(text) = wanted {
        return layer_id(text);
    }
    let mut layers = document.layers().iter();
    let first = layers.find(|layer| matches!(layer.content(), LayerContent::Notes { .. }));
    first
        .map(daidalos_core::document::Layer::id)
        .ok_or_else(|| {
            ToolFailure::new("the map has no notes layer, expected one; add it with edit_layers")
        })
}

fn found(document: &MapDocument, text: &str) -> Result<(LayerId, Note), ToolFailure> {
    let id = NoteId::from_uuid(parse_id("note_id", text)?);
    let mut notes = document
        .layers()
        .iter()
        .flat_map(|layer| layer.notes().iter().map(move |note| (layer.id(), note)));
    let found = notes.find(|(_, note)| note.id == id);
    found
        .map(|(layer, note)| (layer, note.clone()))
        .ok_or_else(|| {
            ToolFailure::invalid("note_id", &text, &"expected the id of a note of this map")
        })
}

fn point(x: f32, y: f32) -> Result<WorldPoint, ToolFailure> {
    WorldPoint::new(x, y).map_err(|error| ToolFailure::new(error.to_string()))
}

/// A nota com os campos dados trocados.
fn dressed(
    mut note: Note,
    text: Option<&str>,
    icon: Option<Icon>,
    color: Option<&str>,
) -> Result<Note, ToolFailure> {
    if let Some(text) = text {
        note.text = NoteText::new(text).map_err(|error| ToolFailure::new(error.to_string()))?;
    }
    if let Some(icon) = icon {
        note.icon = match icon {
            Icon::Note => NoteIcon::Note,
            Icon::Danger => NoteIcon::Danger,
            Icon::Treasure => NoteIcon::Treasure,
            Icon::Enemy => NoteIcon::Enemy,
            Icon::Secret => NoteIcon::Secret,
            Icon::Key => NoteIcon::Key,
        };
    }
    if let Some(color) = color {
        note.color = Color::from_hex(color)
            .map_err(|error| ToolFailure::invalid("color", &color, &error))?;
    }
    Ok(note)
}
