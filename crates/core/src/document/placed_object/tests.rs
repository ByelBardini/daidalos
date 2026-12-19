use uuid::Uuid;

use super::*;
use crate::document::{Color, GroupId, ObjectAssetId, Tint, TintStrength};

const JSON: &str = r#"{"id":"00000000-0000-0000-0000-000000000007","asset":{"kind":"builtin","id":"mesa"},"position":[4.0,5.0],"size":{"width":2.0,"height":1.0},"rotation":90.0,"scale":1.0,"flip_x":true,"flip_y":false,"light":null,"blocks_light":false}"#;

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).unwrap()
}

/// Mesa 2 × 1 centrada em `(4, 5)`.
fn table(degrees: f32, scale: f32) -> PlacedObject {
    PlacedObject {
        id: ObjectId::from_uuid(Uuid::from_u128(7)),
        asset: ObjectRef::Builtin {
            id: ObjectAssetId::new("mesa").unwrap(),
        },
        position: point(4.0, 5.0),
        size: ObjectSize::new(2.0, 1.0).unwrap(),
        rotation: Rotation::new(degrees).unwrap(),
        scale: ObjectScale::new(scale).unwrap(),
        flip_x: true,
        flip_y: false,
        light: None,
        blocks_light: false,
        tint: None,
        group: None,
    }
}

#[test]
fn object_round_trips_in_json() {
    let object = table(90.0, 1.0);
    assert_eq!(serde_json::to_string(&object).unwrap(), JSON);
    assert_eq!(serde_json::from_str::<PlacedObject>(JSON).unwrap(), object);
}

#[test]
fn object_json_with_unknown_field_or_bad_value_fails_to_read() {
    const CASES: [(&str, &str); 5] = [
        (r#""flip_y":false"#, r#""flip_y":false,"tint":1"#),
        (r#""height":1.0"#, r#""height":1.0,"depth":1"#),
        (r#""width":2.0"#, r#""width":41.0"#),
        (r#""scale":1.0"#, r#""scale":11.0"#),
        (r#""rotation":90.0"#, r#""rotation":1e40"#),
    ];
    for (from, to) in CASES {
        let json = JSON.replace(from, to);
        assert!(serde_json::from_str::<PlacedObject>(&json).is_err(), "{to}");
    }
}

#[test]
fn size_outside_the_range_is_refused_citing_the_value() {
    assert!(ObjectSize::new(0.1, 40.0).is_ok());
    for (width, height, value) in [(0.0, 1.0, "0"), (1.0, 41.0, "41"), (f32::NAN, 1.0, "NaN")] {
        let refused = ObjectSize::new(width, height).unwrap_err();
        assert_eq!(
            refused.to_string(),
            format!("object width and height must be 0.1..=40 cells, got {value}")
        );
    }
}

#[test]
fn scale_outside_the_range_is_refused_citing_the_value() {
    assert!(ObjectScale::new(0.1).is_ok());
    assert!(ObjectScale::new(10.0).is_ok());
    assert!(ObjectScale::new(f32::NAN).is_err());
    assert!(ObjectScale::new(11.0).is_err());
    assert_eq!(
        ObjectScale::new(0.05).unwrap_err().to_string(),
        "object scale must be 0.1..=10, got 0.05"
    );
}

#[test]
fn rotation_is_normalized_into_one_turn() {
    // -1e-6 arredonda para 360 no rem_euclid de f32 e precisa voltar a 0.
    const CASES: [(f32, f32); 5] = [
        (375.0, 15.0),
        (-15.0, 345.0),
        (360.0, 0.0),
        (-720.0, 0.0),
        (-1e-6, 0.0),
    ];
    for (given, expected) in CASES {
        let got = Rotation::new(given).unwrap().degrees();
        assert!((got - expected).abs() < 1e-4, "{given} gave {got}");
    }
}

#[test]
fn non_finite_rotation_is_refused_citing_the_value() {
    assert!(Rotation::new(f32::INFINITY).is_err());
    assert_eq!(
        Rotation::new(f32::NAN).unwrap_err().to_string(),
        "object rotation must be a finite number of degrees, got NaN"
    );
}

#[test]
fn rotated_object_contains_points_along_its_turned_width() {
    let object = table(90.0, 1.0);
    assert!(object.contains(point(4.0, 5.9)));
    assert!(!object.contains(point(4.9, 5.0)));
}

#[test]
fn scale_two_doubles_the_box() {
    let bounds = table(0.0, 2.0).bounds();
    assert_eq!(bounds.min(), point(2.0, 4.0));
    assert_eq!(bounds.max(), point(6.0, 6.0));
    assert!(table(0.0, 2.0).contains(point(5.9, 5.0)));
}

#[test]
fn bounds_of_a_rotated_object_swap_width_and_height() {
    let bounds = table(90.0, 1.0).bounds();
    assert!((bounds.width() - 1.0).abs() < 1e-4);
    assert!((bounds.height() - 2.0).abs() < 1e-4);
    assert!((bounds.min().x() - 3.5).abs() < 1e-4);
    assert!((bounds.min().y() - 4.0).abs() < 1e-4);
}

#[test]
fn tinted_and_grouped_object_round_trips_in_json() {
    let object = PlacedObject {
        tint: Some(Tint {
            color: Color::rgb(0x4a, 0x7f, 0xd0),
            strength: TintStrength::new(0.6).unwrap(),
        }),
        group: Some(GroupId::from_uuid(Uuid::from_u128(9))),
        ..table(90.0, 1.0)
    };
    let json = serde_json::to_string(&object).unwrap();
    let tail = r##""tint":{"color":"#4a7fd0","strength":0.6},"group":"00000000-0000-0000-0000-000000000009"}"##;
    assert!(json.ends_with(tail), "{json}");
    assert_eq!(serde_json::from_str::<PlacedObject>(&json).unwrap(), object);
}
