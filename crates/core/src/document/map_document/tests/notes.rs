use super::*;
use crate::document::{Note, NoteIcon, NoteId, NoteText};

const SCHEMA_9_JSON: &str = r##"{"schema_version":9,"name":"Cripta do Rei Afogado","grid":{"color":"#000000","opacity":0.25,"thickness":0.02,"style":"line","visible":true},"background":"#d9cfb8","lighting":{"enabled":false,"ambient":{"color":"#1b2440","darkness":0.7}},"export_area":null,"layers":[{"id":"00000000-0000-7000-8000-000000000001","name":"Chão","visible":true,"locked":false,"opacity":1.0,"content":{"kind":"floor","shapes":[]}},{"id":"00000000-0000-7000-8000-000000000002","name":"Paredes","visible":true,"locked":false,"opacity":1.0,"content":{"kind":"walls","walls":[]}},{"id":"00000000-0000-7000-8000-000000000003","name":"Objetos","visible":true,"locked":false,"opacity":1.0,"content":{"kind":"objects","objects":[]}},{"id":"00000000-0000-7000-8000-000000000004","name":"Iluminação","visible":true,"locked":false,"opacity":1.0,"content":{"kind":"lighting","lights":[],"areas":[]}}]}"##;

fn trap(id: u128, at: (f32, f32)) -> Note {
    Note {
        id: NoteId::from_uuid(Uuid::from_u128(id)),
        position: point(at.0, at.1),
        text: NoteText::new("Armadilha de fosso").unwrap(),
        icon: NoteIcon::Danger,
        color: Color::rgb(0xd9, 0x57, 0x3b),
    }
}

fn notes_layer(id: u128, notes: Vec<Note>) -> Layer {
    let id = LayerId::from_uuid(Uuid::from_u128(id));
    let mut layer = Layer::notes_layer(id, LayerName::new("Notas").unwrap());
    *layer.notes_mut().unwrap() = notes;
    layer
}

#[test]
fn document_with_a_note_round_trips_through_json() {
    let map = crypt_with(vec![notes_layer(5, vec![trap(1, (4.5, 2.5))])]);
    let json = serde_json::to_string(&map).unwrap();
    let content = r##""content":{"kind":"notes","notes":[{"id":"00000000-0000-0000-0000-000000000001","position":[4.5,2.5],"text":"Armadilha de fosso","icon":"danger","color":"#d9573b"}]}"##;
    assert!(json.contains(content), "{json}");
    assert_eq!(read(&json).unwrap(), map);
}

#[test]
fn new_document_has_the_empty_notes_layer_on_top() {
    let map = crypt();
    let top = map.layers().last().unwrap();
    assert_eq!(map.layers().len(), 5);
    assert_eq!(top, &Layer::first_notes());
    assert_eq!((top.id(), top.name().as_str()), (LayerId::FIFTH, "Notas"));
}

#[test]
fn schema_9_json_opens_as_11_with_the_same_four_layers() {
    let migrated = read(SCHEMA_9_JSON).unwrap();
    let ids: Vec<_> = migrated.layers().iter().map(Layer::id).collect();
    let four = [
        LayerId::FIRST,
        LayerId::SECOND,
        LayerId::THIRD,
        LayerId::FOURTH,
    ];
    assert_eq!(ids, four);
    let expected = SCHEMA_9_JSON.replace(r#""schema_version":9"#, r#""schema_version":11"#);
    assert_eq!(serde_json::to_string(&migrated).unwrap(), expected);
}

#[test]
fn same_note_id_in_two_layers_is_refused() {
    let map = crypt_with(vec![
        notes_layer(10, vec![trap(7, (1.0, 1.0))]),
        notes_layer(11, vec![trap(7, (2.0, 2.0))]),
    ]);
    let refused = read(&serde_json::to_string(&map).unwrap()).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "map document has duplicate note id 00000000-0000-0000-0000-000000000007"
    );
}

#[test]
fn visible_note_outside_the_floor_grows_the_content_bounds() {
    let map = crypt_with(vec![
        layer_with(1, vec![room()]),
        notes_layer(5, vec![trap(1, (20.0, -3.0))]),
    ]);
    let expected = WorldRect::from_corners(point(1.0, -3.0), point(20.0, 7.0));
    assert_eq!(map.content_bounds(), Some(expected));
}

#[test]
fn note_of_a_hidden_layer_does_not_grow_the_content_bounds() {
    let mut hidden = notes_layer(5, vec![trap(1, (20.0, -3.0))]);
    hidden.set_visible(false);
    let map = crypt_with(vec![layer_with(1, vec![room()]), hidden]);
    let expected = WorldRect::from_corners(point(1.0, 1.0), point(9.0, 7.0));
    assert_eq!(map.content_bounds(), Some(expected));
}
