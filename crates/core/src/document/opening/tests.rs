use uuid::Uuid;

use super::*;

const SCHEMA_11_DOOR: &str = r#"{"id":"00000000-0000-0000-0000-000000000001","kind":"door","segment":0,"center":0.5,"width":1.0}"#;

fn opening(sprite: OpeningSprite) -> Opening {
    Opening {
        id: OpeningId::from_uuid(Uuid::from_u128(1)),
        kind: OpeningKind::Door,
        segment: 0,
        center: SegmentFraction::MIDDLE,
        width: OpeningWidth::DEFAULT,
        sprite,
        open: false,
        flip_x: false,
        flip_y: false,
    }
}

#[test]
fn each_sprite_belongs_to_one_kind() {
    use OpeningSprite::{
        DoorDouble, DoorGrate, DoorReinforced, DoorWood, WindowBars, WindowGlass, WindowShutter,
    };
    for sprite in [DoorWood, DoorReinforced, DoorDouble, DoorGrate] {
        assert_eq!(sprite.kind(), OpeningKind::Door, "{sprite:?}");
    }
    for sprite in [WindowGlass, WindowBars, WindowShutter] {
        assert_eq!(sprite.kind(), OpeningKind::Window, "{sprite:?}");
    }
}

#[test]
fn a_schema_11_opening_reads_with_the_default_sprite_closed_and_unmirrored() {
    let door: Opening = serde_json::from_str(SCHEMA_11_DOOR).unwrap();
    assert_eq!(door, opening(OpeningSprite::DoorWood));
    let window = SCHEMA_11_DOOR.replace("\"door\"", "\"window\"");
    let window: Opening = serde_json::from_str(&window).unwrap();
    assert_eq!(window.sprite, OpeningSprite::WindowGlass);
    assert!(!window.open && !window.flip_x && !window.flip_y);
}

#[test]
fn a_default_door_writes_the_sprite_and_no_false_flags() {
    let written = serde_json::to_string(&opening(OpeningSprite::DoorWood)).unwrap();
    let expected = SCHEMA_11_DOOR.replace('}', r#","sprite":"door_wood"}"#);
    assert_eq!(written, expected);
}

#[test]
fn a_door_with_everything_on_survives_the_round_trip() {
    let door = Opening {
        open: true,
        flip_x: true,
        flip_y: true,
        ..opening(OpeningSprite::DoorDouble)
    };
    let written = serde_json::to_string(&door).unwrap();
    let flags = r#""sprite":"door_double","open":true,"flip_x":true,"flip_y":true}"#;
    assert!(written.ends_with(flags), "{written}");
    assert_eq!(serde_json::from_str::<Opening>(&written).unwrap(), door);
}

#[test]
fn an_unknown_field_is_still_refused() {
    let json = SCHEMA_11_DOOR.replace('}', r#","locked":true}"#);
    let refused = serde_json::from_str::<Opening>(&json).unwrap_err();
    assert!(refused.to_string().contains("locked"), "{refused}");
}

#[test]
fn changing_kind_takes_the_new_default_sprite_closes_and_keeps_the_mirrors() {
    let door = Opening {
        open: true,
        flip_x: true,
        flip_y: true,
        ..opening(OpeningSprite::DoorGrate)
    };
    let expected = Opening {
        kind: OpeningKind::Window,
        sprite: OpeningSprite::WindowGlass,
        open: false,
        ..door.clone()
    };
    assert_eq!(door.with_kind(OpeningKind::Window), expected);
}

#[test]
fn keeping_the_same_kind_changes_nothing() {
    let door = Opening {
        open: true,
        ..opening(OpeningSprite::DoorGrate)
    };
    assert_eq!(door.with_kind(OpeningKind::Door), door);
}
