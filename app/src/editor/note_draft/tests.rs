use daidalos_core::document::DocumentName;
use daidalos_core::geometry::WorldPoint;
use uuid::Uuid;

use super::*;
use crate::editor::map_editing::MapEditing;
use crate::editor::note_gesture::new_note;

fn id(number: u128) -> NoteId {
    NoteId::from_uuid(Uuid::from_u128(number))
}

fn note() -> Note {
    let position = WorldPoint::new(2.0, 2.0).expect("finite");
    Note {
        text: NoteText::new("Cofre").expect("short"),
        ..new_note(id(1), position)
    }
}

/// Um mapa com [`note`] na camada de Notas.
fn crypt() -> MapEditing {
    let name = DocumentName::new("Cripta").expect("valid name");
    let mut editing = MapEditing::new(MapDocument::new(name));
    let add = EditCommand::AddNotes {
        layer: LayerId::FIFTH,
        notes: vec![note()],
    };
    editing.execute(add).expect("the notes layer takes a note");
    editing
}

fn draft(text: &str) -> NoteDraft {
    NoteDraft {
        layer: LayerId::FIFTH,
        id: id(1),
        text: text.to_owned(),
    }
}

#[test]
fn excess_counts_chars_past_the_limit() {
    const CASES: [(usize, usize); 4] = [(0, 0), (2000, 0), (2001, 1), (2134, 134)];
    for (length, excess) in CASES {
        assert_eq!(excess_chars(&"é".repeat(length)), excess, "{length}");
    }
}

#[test]
fn a_changed_text_is_one_replace_with_the_rest_of_the_note_kept() {
    let step = draft("Cofre do rei").step(crypt().document());
    let expected = Note {
        text: NoteText::new("Cofre do rei").expect("short"),
        ..note()
    };
    let notes = vec![expected];
    let layer = LayerId::FIFTH;
    assert_eq!(
        step,
        DraftStep::Replace(EditCommand::ReplaceNotes { layer, notes })
    );
}

#[test]
fn the_same_text_is_no_step() {
    assert_eq!(draft("Cofre").step(crypt().document()), DraftStep::Nothing);
}

#[test]
fn emptying_the_text_is_a_step() {
    let step = draft("").step(crypt().document());
    assert!(matches!(step, DraftStep::Replace(_)), "{step:?}");
}

#[test]
fn a_text_over_the_limit_is_too_long() {
    let step = draft(&"a".repeat(2134)).step(crypt().document());
    assert_eq!(step, DraftStep::TooLong);
}

#[test]
fn a_draft_of_a_note_that_is_gone_is_no_step_even_when_too_long() {
    let mut editing = crypt();
    editing.undo().expect("the add undoes");
    assert_eq!(
        draft("Cofre do rei").step(editing.document()),
        DraftStep::Nothing
    );
    assert_eq!(
        draft(&"a".repeat(2134)).step(editing.document()),
        DraftStep::Nothing
    );
}

#[test]
fn a_new_icon_is_a_replace_of_only_the_icon() {
    let command = restyle(LayerId::FIFTH, &note(), PinLook::Icon(NoteIcon::Danger));
    let notes = vec![Note {
        icon: NoteIcon::Danger,
        ..note()
    }];
    let layer = LayerId::FIFTH;
    assert_eq!(command, Some(EditCommand::ReplaceNotes { layer, notes }));
}

#[test]
fn a_new_color_is_a_replace_of_only_the_color() {
    let red = Color::rgb(0xd9, 0x57, 0x3b);
    let command = restyle(LayerId::FIFTH, &note(), PinLook::Color(red));
    let notes = vec![Note {
        color: red,
        ..note()
    }];
    let layer = LayerId::FIFTH;
    assert_eq!(command, Some(EditCommand::ReplaceNotes { layer, notes }));
}

#[test]
fn the_look_the_note_already_has_is_no_step() {
    let same = [PinLook::Icon(note().icon), PinLook::Color(note().color)];
    for look in same {
        assert_eq!(restyle(LayerId::FIFTH, &note(), look), None, "{look:?}");
    }
}

#[test]
fn the_card_sits_beside_the_pin_and_stays_inside_the_viewport() {
    const VIEW: (f32, f32) = (1000.0, 700.0);
    const CARD: (f32, f32) = (288.0, 300.0);
    type Case = (&'static str, (f32, f32), (f32, f32));
    const CASES: [Case; 6] = [
        ("fits on the right", (300.0, 200.0), (335.0, 185.0)),
        ("turns left", (800.0, 200.0), (477.0, 185.0)),
        ("moves up", (300.0, 650.0), (335.0, 392.0)),
        ("pin above the view", (300.0, -400.0), (335.0, 8.0)),
        ("pin left of the view", (-900.0, 200.0), (8.0, 185.0)),
        ("pin right of the view", (5000.0, 200.0), (704.0, 185.0)),
    ];
    for (case, pin, expected) in CASES {
        let (x, y) = card_corner(pin, VIEW, CARD);
        let off = (x - expected.0).abs() + (y - expected.1).abs();
        assert!(off < 0.01, "{case}: got ({x}, {y}), expected {expected:?}");
    }
}

#[test]
fn a_viewport_smaller_than_the_card_keeps_the_top_left_corner_visible() {
    let (x, y) = card_corner((50.0, 50.0), (200.0, 100.0), (288.0, 300.0));
    assert!((x - 8.0).abs() + (y - 8.0).abs() < 0.01, "({x}, {y})");
}
