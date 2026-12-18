use uuid::Uuid;

use super::super::fixtures::{document_with_layers, layer_id};
use crate::commands::{CommandError, EditCommand};
use crate::document::{
    Color, Layer, LayerId, LayerName, MapDocument, Note, NoteIcon, NoteId, NoteText,
};
use crate::geometry::WorldPoint;

/// O id da camada de Notas dos testes.
const NOTES: u128 = 7;

fn note_id(n: u128) -> NoteId {
    NoteId::from_uuid(Uuid::from_u128(n))
}

fn note_with(n: u128, text: &str, color: Color) -> Note {
    Note {
        id: note_id(n),
        position: WorldPoint::new(1.5, 2.5).unwrap(),
        text: NoteText::new(text).unwrap(),
        icon: NoteIcon::Note,
        color,
    }
}

fn note(n: u128) -> Note {
    note_with(n, "Armadilha", Color::rgb(0x8f, 0xae, 0x6b))
}

/// Chão embaixo e a camada de Notas com as notas `ids`.
fn document_with_notes(ids: &[u128]) -> MapDocument {
    let mut layer = Layer::notes_layer(layer_id(NOTES), LayerName::new("Notas").unwrap());
    let notes = layer.notes_mut().unwrap();
    notes.extend(ids.iter().map(|&n| note(n)));
    let mut document = document_with_layers(1);
    document.layers_mut().push(layer);
    document
}

fn add(layer: LayerId, ids: &[u128]) -> EditCommand {
    let notes = ids.iter().map(|&n| note(n)).collect();
    EditCommand::AddNotes { layer, notes }
}

fn remove(layer: LayerId, ids: &[u128]) -> EditCommand {
    let ids = ids.iter().map(|&n| note_id(n)).collect();
    EditCommand::RemoveNotes { layer, ids }
}

fn restore(layer: LayerId, entries: &[(usize, u128)]) -> EditCommand {
    let notes = entries.iter().map(|&(i, n)| (i, note(n))).collect();
    EditCommand::RestoreNotes { layer, notes }
}

fn replace(layer: LayerId, ids: &[u128]) -> EditCommand {
    let notes = ids.iter().map(|&n| note(n)).collect();
    EditCommand::ReplaceNotes { layer, notes }
}

fn move_to(layer: LayerId, id: u128, to_index: usize) -> EditCommand {
    EditCommand::MoveNote {
        layer,
        id: note_id(id),
        to_index,
    }
}

/// Os cinco comandos, todos válidos num documento com a nota 1.
fn five_commands(layer: LayerId) -> [EditCommand; 5] {
    [
        add(layer, &[2]),
        remove(layer, &[1]),
        restore(layer, &[(0, 2)]),
        replace(layer, &[1]),
        move_to(layer, 1, 0),
    ]
}

fn note_ids(document: &MapDocument) -> Vec<NoteId> {
    let layer = document.layer(layer_id(NOTES)).unwrap();
    layer.notes().iter().map(|note| note.id).collect()
}

fn ids(expected: &[u128]) -> Vec<NoteId> {
    expected.iter().map(|&n| note_id(n)).collect()
}

fn assert_refused(before: &MapDocument, command: EditCommand, expected: CommandError) {
    let mut document = before.clone();
    let label = format!("{command:?}");
    let refused = command.apply(&mut document);
    assert_eq!(refused, Err(expected), "{label}");
    assert_eq!(&document, before, "{label} changed the document");
}

#[test]
fn adding_notes_appends_them_and_the_inverse_is_exact() {
    let before = document_with_notes(&[1]);
    let mut document = before.clone();
    let inverse = add(layer_id(NOTES), &[2, 3]).apply(&mut document).unwrap();
    assert_eq!(note_ids(&document), ids(&[1, 2, 3]));
    assert_eq!(inverse, remove(layer_id(NOTES), &[2, 3]));
    inverse.apply(&mut document).unwrap();
    assert_eq!(document, before);
}

#[test]
fn removing_the_first_and_third_of_four_restores_them_where_they_were() {
    let before = document_with_notes(&[1, 2, 3, 4]);
    let mut document = before.clone();
    let inverse = remove(layer_id(NOTES), &[3, 1])
        .apply(&mut document)
        .unwrap();
    assert_eq!(note_ids(&document), ids(&[2, 4]));
    assert_eq!(inverse, restore(layer_id(NOTES), &[(0, 1), (2, 3)]));
    inverse.apply(&mut document).unwrap();
    assert_eq!(document, before);
}

#[test]
fn replacing_text_and_color_keeps_the_order_and_the_inverse_brings_the_old_ones() {
    let before = document_with_notes(&[1, 2]);
    let mut document = before.clone();
    let changed = note_with(1, "Cofre do rei", Color::rgb(0xff, 0, 0));
    let command = EditCommand::ReplaceNotes {
        layer: layer_id(NOTES),
        notes: vec![changed.clone()],
    };
    let inverse = command.apply(&mut document).unwrap();
    let layer = document.layer(layer_id(NOTES)).unwrap();
    assert_eq!(layer.notes(), [changed, note(2)]);
    assert_eq!(inverse, replace(layer_id(NOTES), &[1]));
    inverse.apply(&mut document).unwrap();
    assert_eq!(document, before);
}

#[test]
fn moving_the_fourth_note_to_the_front_reorders_and_the_inverse_returns() {
    let before = document_with_notes(&[1, 2, 3, 4]);
    let mut document = before.clone();
    let inverse = move_to(layer_id(NOTES), 4, 0).apply(&mut document).unwrap();
    assert_eq!(note_ids(&document), ids(&[4, 1, 2, 3]));
    assert_eq!(inverse, move_to(layer_id(NOTES), 4, 3));
    inverse.apply(&mut document).unwrap();
    assert_eq!(document, before);
}

#[test]
fn moving_a_note_to_the_last_index_puts_it_at_the_end() {
    let mut document = document_with_notes(&[1, 2, 3]);
    move_to(layer_id(NOTES), 1, 2).apply(&mut document).unwrap();
    assert_eq!(note_ids(&document), ids(&[2, 3, 1]));
}

#[test]
fn moving_a_note_to_its_own_index_changes_nothing() {
    let before = document_with_notes(&[1, 2, 3]);
    let mut document = before.clone();
    let inverse = move_to(layer_id(NOTES), 2, 1).apply(&mut document).unwrap();
    assert_eq!(document, before);
    assert_eq!(inverse, move_to(layer_id(NOTES), 2, 1));
}

#[test]
fn moving_a_note_to_len_is_refused_citing_the_last_index() {
    let before = document_with_notes(&[1, 2, 3]);
    let expected = CommandError::IndexOutOfRange { index: 3, len: 2 };
    assert_refused(&before, move_to(layer_id(NOTES), 1, 3), expected);
}

#[test]
fn restoring_past_the_end_is_refused_without_inserting_the_valid_ones() {
    let before = document_with_notes(&[1]);
    let expected = CommandError::IndexOutOfRange { index: 5, len: 2 };
    assert_refused(
        &before,
        restore(layer_id(NOTES), &[(0, 2), (5, 3)]),
        expected,
    );
}

#[test]
fn every_command_on_a_floor_layer_is_refused_expecting_notes() {
    let before = document_with_notes(&[1]);
    for command in five_commands(LayerId::FIRST) {
        let expected = CommandError::WrongLayerKind {
            id: LayerId::FIRST,
            expected: "notes",
        };
        assert_refused(&before, command, expected);
    }
}

#[test]
fn every_command_on_a_locked_layer_is_refused_with_layer_locked() {
    let mut before = document_with_notes(&[1]);
    let id = layer_id(NOTES);
    before.layer_mut(id).unwrap().set_locked(true);
    for command in five_commands(id) {
        assert_refused(&before, command, CommandError::LayerLocked { id });
    }
}

#[test]
fn every_command_on_a_missing_layer_is_refused_with_layer_not_found() {
    let before = document_with_notes(&[1]);
    let id = layer_id(99);
    for command in five_commands(id) {
        assert_refused(&before, command, CommandError::LayerNotFound { id });
    }
}

#[test]
fn an_id_outside_the_layer_is_refused_with_note_not_found() {
    let before = document_with_notes(&[1]);
    let layer = layer_id(NOTES);
    let commands = [
        remove(layer, &[1, 9]),
        replace(layer, &[1, 9]),
        move_to(layer, 9, 99),
    ];
    for command in commands {
        let expected = CommandError::NoteNotFound { id: note_id(9) };
        assert_refused(&before, command, expected);
    }
}

#[test]
fn a_repeated_id_is_refused_with_duplicate_id() {
    let mut before = document_with_notes(&[1]);
    let mut other = Layer::notes_layer(layer_id(8), LayerName::new("Outras").unwrap());
    other.notes_mut().unwrap().push(note(5));
    before.layers_mut().push(other);
    let layer = layer_id(NOTES);
    let cases = [
        (add(layer, &[2, 1]), 1),
        (add(layer, &[5]), 5),
        (add(layer, &[2, 2]), 2),
        (restore(layer, &[(9, 5)]), 5),
        (replace(layer, &[1, 1]), 1),
    ];
    for (command, repeated) in cases {
        let id = Uuid::from_u128(repeated);
        assert_refused(&before, command, CommandError::DuplicateId { id });
    }
}

#[test]
fn the_lock_is_checked_before_ids_and_the_kind_before_the_lock() {
    let mut before = document_with_notes(&[1]);
    let id = layer_id(NOTES);
    before.layer_mut(id).unwrap().set_locked(true);
    before.layer_mut(LayerId::FIRST).unwrap().set_locked(true);
    assert_refused(
        &before,
        move_to(id, 9, 99),
        CommandError::LayerLocked { id },
    );
    let expected = CommandError::WrongLayerKind {
        id: LayerId::FIRST,
        expected: "notes",
    };
    assert_refused(&before, move_to(LayerId::FIRST, 9, 99), expected);
}
