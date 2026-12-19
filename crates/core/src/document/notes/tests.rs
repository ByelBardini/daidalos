use uuid::Uuid;

use super::*;
use crate::document::{DocumentName, Layer, LayerName};

fn note(id: u128) -> Note {
    Note {
        id: NoteId::from_uuid(Uuid::from_u128(id)),
        position: WorldPoint::new(1.0, 1.0).unwrap(),
        text: NoteText::default(),
        icon: NoteIcon::Note,
        color: Color::rgb(0xd8, 0xb2, 0x5a),
    }
}

fn layer_of(id: u128, notes: &[u128]) -> Layer {
    let id = LayerId::from_uuid(Uuid::from_u128(id));
    let mut layer = Layer::notes_layer(id, LayerName::new("Notas").unwrap());
    *layer.notes_mut().unwrap() = notes.iter().map(|id| note(*id)).collect();
    layer
}

fn map_of(layers: Vec<Layer>) -> MapDocument {
    let mut map = MapDocument::new(DocumentName::new("Cripta").unwrap());
    *map.layers_mut() = layers;
    map
}

fn numbers_and_ids(map: &MapDocument) -> Vec<(usize, u128)> {
    let numbered = numbered_notes(map).into_iter();
    numbered
        .map(|entry| (entry.number, entry.note.id.as_uuid().as_u128()))
        .collect()
}

#[test]
fn empty_text_is_accepted() {
    assert_eq!(NoteText::new("").unwrap().as_str(), "");
}

#[test]
fn text_of_2000_chars_is_accepted() {
    let text = "a".repeat(2000);
    assert_eq!(NoteText::new(&text).unwrap().as_str(), text);
}

#[test]
fn text_of_2001_chars_is_refused_citing_2001() {
    let refused = NoteText::new(&"a".repeat(2001)).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "note text must be 0..=2000 chars, got 2001"
    );
}

#[test]
fn text_of_2000_accented_chars_is_accepted_because_chars_are_counted() {
    let text = "ç".repeat(2000);
    assert_eq!(text.len(), 4000);
    assert_eq!(NoteText::new(&text).unwrap().as_str(), text);
}

#[test]
fn text_is_kept_with_its_spaces_and_line_breaks() {
    let text = "  CD 15\n2d6 de queda ";
    assert_eq!(NoteText::new(text).unwrap().as_str(), text);
}

#[test]
fn json_text_over_the_limit_is_refused() {
    let json = format!("\"{}\"", "a".repeat(2001));
    let refused = serde_json::from_str::<NoteText>(&json).unwrap_err();
    assert!(refused.to_string().contains("got 2001"), "{refused}");
}

#[test]
fn note_with_an_unknown_field_is_refused() {
    let json = r##"{"id":"00000000-0000-0000-0000-000000000001","position":[1.0,1.0],"text":"","icon":"key","color":"#d8b25a","size":2}"##;
    let refused = serde_json::from_str::<Note>(json).unwrap_err();
    assert!(
        refused.to_string().contains("unknown field `size`"),
        "{refused}"
    );
}

#[test]
fn numbers_run_from_the_bottom_layer_up_counting_the_hidden_one() {
    let mut below = layer_of(10, &[21, 22]);
    below.set_visible(false);
    let map = map_of(vec![
        below,
        Layer::first_floor(),
        layer_of(11, &[31, 32, 33]),
    ]);
    assert_eq!(
        numbers_and_ids(&map),
        [(1, 21), (2, 22), (3, 31), (4, 32), (5, 33)]
    );
}

#[test]
fn numbers_follow_the_order_of_the_vector_not_the_ids() {
    let map = map_of(vec![layer_of(10, &[9, 3, 5])]);
    assert_eq!(numbers_and_ids(&map), [(1, 9), (2, 3), (3, 5)]);
}

#[test]
fn each_numbered_note_names_its_layer() {
    let map = map_of(vec![layer_of(10, &[1]), layer_of(11, &[2])]);
    let layers: Vec<u128> = numbered_notes(&map)
        .iter()
        .map(|entry| entry.layer.as_uuid().as_u128())
        .collect();
    assert_eq!(layers, [10, 11]);
}
