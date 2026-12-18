use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    Color, DocumentName, Layer, LayerId, LayerName, MapDocument, Note, NoteIcon, NoteId, NoteText,
};
use daidalos_core::geometry::WorldPoint;
use uuid::Uuid;

use super::*;

fn note(number: u128, text: &str) -> Note {
    Note {
        id: NoteId::from_uuid(Uuid::from_u128(number)),
        position: WorldPoint::new(2.0, 2.0).expect("finite"),
        text: NoteText::new(text).expect("short"),
        icon: NoteIcon::Note,
        color: Color::rgb(0xd8, 0xb2, 0x5a),
    }
}

fn upper_layer() -> LayerId {
    LayerId::from_uuid(Uuid::from_u128(900))
}

/// Notas 1 e 2 na 5ª camada; a 3 numa camada de Notas acima.
fn two_layers() -> MapEditing {
    let name = DocumentName::new("Cripta").expect("valid name");
    let mut editing = MapEditing::new(MapDocument::new(name));
    let layer_name = LayerName::new("Segredos").expect("valid name");
    let commands = [
        EditCommand::AddNotes {
            layer: LayerId::FIFTH,
            notes: vec![note(1, "Fosso\nfundo"), note(2, "\n  \n")],
        },
        EditCommand::AddLayer {
            index: 5,
            layer: Layer::notes_layer(upper_layer(), layer_name),
        },
        EditCommand::AddNotes {
            layer: upper_layer(),
            notes: vec![note(3, "  Cofre  ")],
        },
    ];
    for command in commands {
        editing.execute(command).expect("the test command applies");
    }
    editing.set_active_layer(upper_layer());
    editing
}

fn rows(editing: &MapEditing) -> Vec<NoteRow> {
    note_rows(editing, false).expect("the map has notes layers")
}

#[test]
fn rows_follow_the_numbers_with_the_position_inside_each_layer() {
    let rows = rows(&two_layers());
    let found: Vec<(usize, LayerId, usize)> = rows
        .iter()
        .map(|row| (row.number, row.layer, row.index))
        .collect();
    let expected = [
        (1, LayerId::FIFTH, 0),
        (2, LayerId::FIFTH, 1),
        (3, upper_layer(), 0),
    ];
    assert_eq!(found, expected);
}

#[test]
fn the_line_is_the_first_written_one_with_dots_when_more_follows() {
    let lines: Vec<Option<String>> = rows(&two_layers())
        .into_iter()
        .map(|row| row.line)
        .collect();
    let expected = [Some("Fosso…".to_owned()), None, Some("Cofre".to_owned())];
    assert_eq!(lines, expected);
}

#[test]
fn a_hidden_layer_leaves_the_list_and_the_others_keep_their_numbers() {
    let mut editing = two_layers();
    let hide = EditCommand::SetLayerVisible {
        id: LayerId::FIFTH,
        visible: false,
    };
    editing.execute(hide).expect("hides");
    let numbers: Vec<usize> = rows(&editing).iter().map(|row| row.number).collect();
    assert_eq!(numbers, [3]);
}

#[test]
fn a_locked_layer_or_a_stopped_save_does_not_move_rows() {
    let mut editing = two_layers();
    let lock = EditCommand::SetLayerLocked {
        id: LayerId::FIFTH,
        locked: true,
    };
    editing.execute(lock).expect("locks");
    let movable: Vec<bool> = rows(&editing).iter().map(|row| row.movable).collect();
    assert_eq!(movable, [false, false, true]);
    let stopped = note_rows(&editing, true).expect("the map has notes layers");
    assert!(stopped.iter().all(|row| !row.movable));
}

#[test]
fn the_selected_note_marks_its_row() {
    let mut editing = two_layers();
    editing.select_note(note(3, "").id);
    let selected: Vec<bool> = rows(&editing).iter().map(|row| row.selected).collect();
    assert_eq!(selected, [false, false, true]);
}

#[test]
fn a_map_without_a_notes_layer_has_no_rows_to_show() {
    let mut editing = two_layers();
    for id in [LayerId::FIFTH, upper_layer()] {
        editing
            .execute(EditCommand::RemoveLayer { id })
            .expect("removes");
    }
    assert_eq!(note_rows(&editing, false), None);
}
