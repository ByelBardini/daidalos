use super::*;
use crate::document::{
    ObjectAssetId, ObjectId, ObjectRef, ObjectScale, ObjectSize, PlacedObject, Rotation,
};

fn barrel(id: u128, x: f32, y: f32) -> PlacedObject {
    PlacedObject {
        id: ObjectId::from_uuid(Uuid::from_u128(id)),
        asset: ObjectRef::Builtin {
            id: ObjectAssetId::new("barril").unwrap(),
        },
        position: point(x, y),
        size: ObjectSize::new(2.0, 1.0).unwrap(),
        rotation: Rotation::default(),
        scale: ObjectScale::DEFAULT,
        flip_x: false,
        flip_y: false,
        light: None,
        blocks_light: false,
        tint: None,
        group: None,
    }
}

fn objects_layer(id: u128, objects: Vec<PlacedObject>) -> Layer {
    let mut layer = Layer::objects_layer(
        LayerId::from_uuid(Uuid::from_u128(id)),
        LayerName::new("Objetos").unwrap(),
    );
    *layer.objects_mut().unwrap() = objects;
    layer
}

#[test]
fn schema_5_opens_as_schema_11_without_gaining_a_layer() {
    let migrated = read(SCHEMA_5_JSON).unwrap();
    assert_eq!(migrated.schema_version().get(), 11);
    let expected = crypt_with(vec![Layer::first_floor(), Layer::first_walls()]);
    assert_eq!(migrated, expected);
    let written = serde_json::to_string(&migrated).unwrap();
    let upgraded = SCHEMA_5_JSON
        .replace(r#""schema_version":5"#, r#""schema_version":11"#)
        .replace(
            r#""layers":"#,
            r##""lighting":{"enabled":false,"ambient":{"color":"#1b2440","darkness":0.7}},"export_area":null,"layers":"##,
        );
    assert_eq!(written, upgraded);
}

#[test]
fn document_with_objects_round_trips() {
    let map = crypt_with(vec![objects_layer(1, vec![barrel(1, 3.0, 3.0)])]);
    let json = serde_json::to_string(&map).unwrap();
    assert!(json.contains(r#""kind":"objects","objects":[{"#), "{json}");
    assert_eq!(read(&json).unwrap(), map);
}

#[test]
fn same_object_id_in_two_layers_is_refused_citing_it() {
    let map = crypt_with(vec![
        objects_layer(1, vec![barrel(1, 0.0, 0.0)]),
        objects_layer(2, vec![barrel(1, 5.0, 5.0)]),
    ]);
    let json = serde_json::to_string(&map).unwrap();
    let refused = read(&json).unwrap_err();
    assert!(
        refused.to_string().contains(&format!(
            "map document has duplicate object id {}",
            Uuid::from_u128(1)
        )),
        "{refused}"
    );
}

#[test]
fn same_object_id_twice_in_one_layer_is_refused() {
    let twice = vec![barrel(1, 0.0, 0.0), barrel(1, 5.0, 5.0)];
    let map = crypt_with(vec![objects_layer(1, twice)]);
    let json = serde_json::to_string(&map).unwrap();
    let refused = read(&json).unwrap_err();
    assert!(
        refused.to_string().contains("duplicate object id"),
        "{refused}"
    );
}

#[test]
fn content_bounds_joins_shapes_and_objects_and_skips_a_hidden_objects_layer() {
    let mut hidden = objects_layer(3, vec![barrel(2, 40.0, 40.0)]);
    hidden.set_visible(false);
    let map = crypt_with(vec![
        layer_with(1, vec![room()]),
        objects_layer(2, vec![barrel(1, 12.0, 8.0)]),
        hidden,
    ]);
    let expected = WorldRect::from_corners(point(1.0, 1.0), point(13.0, 8.5));
    assert_eq!(map.content_bounds(), Some(expected));
}
