use uuid::Uuid;

use super::*;
use crate::document::{Color, GroupId, OpeningKind, OpeningSprite, OpeningWidth, SegmentFraction};

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).unwrap()
}

fn stone() -> Paint {
    Paint::Solid(Color::rgb(0x5b, 0x56, 0x4d))
}

fn opening(id: u128, segment: usize, center: f32, width: f32) -> Opening {
    Opening {
        id: OpeningId::from_uuid(Uuid::from_u128(id)),
        kind: OpeningKind::Door,
        segment,
        center: SegmentFraction::new(center).unwrap(),
        width: OpeningWidth::new(width).unwrap(),
        sprite: OpeningSprite::DoorWood,
        open: false,
        flip_x: false,
        flip_y: false,
    }
}

fn build(points: Vec<WorldPoint>, closed: bool, openings: Vec<Opening>) -> Result<Wall, WallError> {
    Wall::new(
        WallId::from_uuid(Uuid::from_u128(1)),
        points,
        closed,
        WallThickness::DEFAULT,
        stone(),
        openings,
    )
}

fn line(length: f32) -> Vec<WorldPoint> {
    vec![point(0.0, 0.0), point(length, 0.0)]
}

#[test]
fn open_wall_with_two_points_has_one_segment_and_keeps_what_came_in() {
    let wall = build(line(6.0), false, vec![]).unwrap();
    assert_eq!(wall.id(), WallId::from_uuid(Uuid::from_u128(1)));
    assert_eq!(wall.points(), [point(0.0, 0.0), point(6.0, 0.0)]);
    assert!(!wall.is_closed());
    assert_eq!(wall.thickness().get(), 0.2);
    assert_eq!(wall.paint(), &stone());
    assert_eq!(wall.openings(), []);
    assert_eq!(wall.segment_count(), 1);
}

#[test]
fn closed_wall_with_four_points_has_four_segments_and_closes_back() {
    let square = vec![
        point(0.0, 0.0),
        point(4.0, 0.0),
        point(4.0, 4.0),
        point(0.0, 4.0),
    ];
    let wall = build(square, true, vec![]).unwrap();
    assert_eq!(wall.segment_count(), 4);
    let last = wall.segments().last().unwrap();
    assert_eq!((last.start, last.end), (point(0.0, 4.0), point(0.0, 0.0)));
    assert_eq!(wall.segments().count(), 4);
}

#[test]
fn thickness_accepts_one_and_refuses_zero_over_one_and_nan() {
    assert!(WallThickness::new(1.0).is_ok());
    for value in [0.0, 1.01, f32::NAN] {
        let message = WallThickness::new(value).unwrap_err().to_string();
        assert_eq!(
            message,
            format!("wall thickness must be (0.0, 1.0] cells, got {value}")
        );
    }
}

#[test]
fn open_wall_with_one_point_is_refused() {
    let refused = build(vec![point(0.0, 0.0)], false, vec![]).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "wall must have >= 2 distinct points, got 1"
    );
}

#[test]
fn closed_wall_with_two_points_is_refused() {
    let refused = build(line(3.0), true, vec![]).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "closed wall must have >= 3 distinct points, got 2"
    );
}

#[test]
fn equal_consecutive_points_are_refused_citing_the_segment() {
    let points = vec![point(0.0, 0.0), point(2.0, 0.0), point(2.0, 0.0)];
    let refused = build(points, false, vec![]).unwrap_err();
    assert_eq!(refused, WallError::ZeroLengthSegment { segment: 1 });
}

#[test]
fn closing_segment_with_equal_ends_is_refused() {
    let points = vec![point(0.0, 0.0), point(2.0, 0.0), point(0.0, 0.0)];
    let refused = build(points, true, vec![]).unwrap_err();
    assert_eq!(refused, WallError::ZeroLengthSegment { segment: 2 });
}

#[test]
fn opening_width_accepts_the_edges_and_refuses_outside() {
    assert!(OpeningWidth::new(0.5).is_ok());
    assert!(OpeningWidth::new(4.0).is_ok());
    for value in [0.4, 4.5, f32::NAN] {
        let message = OpeningWidth::new(value).unwrap_err().to_string();
        assert_eq!(
            message,
            format!("opening width must be 0.5..=4.0 cells, got {value}")
        );
    }
}

#[test]
fn segment_fraction_accepts_the_edges_and_refuses_outside() {
    assert!(SegmentFraction::new(0.0).is_ok());
    assert!(SegmentFraction::new(1.0).is_ok());
    for value in [-0.1, 1.1, f32::NAN] {
        let message = SegmentFraction::new(value).unwrap_err().to_string();
        assert_eq!(
            message,
            format!("segment fraction must be 0.0..=1.0, got {value}")
        );
    }
}

#[test]
fn opening_wider_than_the_segment_is_refused_with_both_lengths() {
    let refused = build(line(2.0), false, vec![opening(10, 0, 0.5, 3.0)]).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "opening does not fit: segment 0 is 2 cells long, opening needs 3"
    );
}

#[test]
fn opening_that_sticks_out_of_one_end_is_refused() {
    let refused = build(line(4.0), false, vec![opening(10, 0, 0.1, 2.0)]).unwrap_err();
    assert!(matches!(
        refused,
        WallError::OpeningDoesNotFit { segment: 0, .. }
    ));
}

#[test]
fn opening_touching_both_ends_of_the_segment_fits() {
    assert!(build(line(2.0), false, vec![opening(10, 0, 0.5, 2.0)]).is_ok());
}

#[test]
fn opening_on_a_missing_segment_is_refused_citing_both_numbers() {
    let refused = build(line(6.0), false, vec![opening(10, 5, 0.5, 1.0)]).unwrap_err();
    assert_eq!(refused.to_string(), "opening segment must be < 1, got 5");
}

#[test]
fn overlapping_openings_on_one_segment_are_refused() {
    let openings = vec![opening(10, 0, 0.4, 2.0), opening(11, 0, 0.5, 2.0)];
    let refused = build(line(10.0), false, openings).unwrap_err();
    assert!(matches!(
        refused,
        WallError::OverlappingOpenings { segment: 0, .. }
    ));
}

#[test]
fn touching_openings_on_one_segment_are_accepted() {
    let openings = vec![opening(10, 0, 0.25, 2.0), opening(11, 0, 0.45, 2.0)];
    assert!(build(line(10.0), false, openings).is_ok());
}

#[test]
fn openings_at_the_same_place_on_different_segments_are_accepted() {
    let points = vec![point(0.0, 0.0), point(6.0, 0.0), point(6.0, 6.0)];
    let openings = vec![opening(10, 0, 0.5, 1.0), opening(11, 1, 0.5, 1.0)];
    assert!(build(points, false, openings).is_ok());
}

#[test]
fn repeated_opening_id_is_refused() {
    let openings = vec![opening(10, 0, 0.2, 1.0), opening(10, 0, 0.8, 1.0)];
    let refused = build(line(10.0), false, openings).unwrap_err();
    assert_eq!(
        refused,
        WallError::DuplicateOpeningId {
            id: OpeningId::from_uuid(Uuid::from_u128(10))
        }
    );
}

const WALL_JSON: &str = r##"{"id":"00000000-0000-0000-0000-000000000001","points":[[0.0,0.0],[6.0,0.0]],"closed":false,"thickness":0.2,"paint":{"kind":"color","color":"#5b564d"},"openings":[{"id":"00000000-0000-0000-0000-00000000000a","kind":"door","segment":0,"center":0.5,"width":1.0,"sprite":"door_wood"}]}"##;

#[test]
fn wall_json_reads_back_equal_and_writes_the_same_text() {
    let wall: Wall = serde_json::from_str(WALL_JSON).unwrap();
    assert_eq!(wall.openings(), [opening(10, 0, 0.5, 1.0)]);
    assert_eq!(serde_json::to_string(&wall).unwrap(), WALL_JSON);
}

#[test]
fn wall_json_with_an_unknown_field_fails() {
    let json = WALL_JSON.replacen("\"closed\"", "\"shadow\":true,\"closed\"", 1);
    assert!(serde_json::from_str::<Wall>(&json).is_err());
}

#[test]
fn opening_json_with_an_unknown_field_fails() {
    let json = WALL_JSON.replacen("\"kind\":\"door\"", "\"kind\":\"door\",\"flip\":true", 1);
    assert!(serde_json::from_str::<Wall>(&json).is_err());
}

#[test]
fn wall_json_that_breaks_a_rule_fails_to_read() {
    let json = WALL_JSON.replace("\"width\":1.0", "\"width\":9.0");
    assert!(serde_json::from_str::<Wall>(&json).is_err());
    let json = WALL_JSON.replace("[6.0,0.0]", "[0.0,0.0]");
    assert!(serde_json::from_str::<Wall>(&json).is_err());
}

fn group() -> GroupId {
    GroupId::from_uuid(Uuid::from_u128(9))
}

#[test]
fn grouped_wall_round_trips_through_json() {
    let wall = build(line(6.0), false, vec![])
        .unwrap()
        .with_group(Some(group()));
    let json = serde_json::to_string(&wall).unwrap();
    assert!(
        json.contains(r#""group":"00000000-0000-0000-0000-000000000009""#),
        "{json}"
    );
    assert_eq!(serde_json::from_str::<Wall>(&json).unwrap(), wall);
}

#[test]
fn ungrouped_wall_writes_no_group_field() {
    let wall = build(line(6.0), false, vec![]).unwrap();
    let json = serde_json::to_string(&wall).unwrap();
    assert!(!json.contains("group"), "{json}");
}

#[test]
fn a_door_sprite_on_a_window_is_refused_citing_it() {
    let window = Opening {
        kind: OpeningKind::Window,
        sprite: OpeningSprite::DoorGrate,
        ..opening(7, 0, 0.5, 1.0)
    };
    let refused = build(line(6.0), false, vec![window]).unwrap_err();
    assert_eq!(
        refused,
        WallError::SpriteOfAnotherKind {
            opening: OpeningId::from_uuid(Uuid::from_u128(7)),
            kind: OpeningKind::Window,
            sprite: OpeningSprite::DoorGrate,
        }
    );
    let message = refused.to_string();
    assert!(
        message.ends_with("needs a Window sprite, got DoorGrate"),
        "{message}"
    );
}

#[test]
fn an_open_window_is_refused() {
    let window = Opening {
        kind: OpeningKind::Window,
        sprite: OpeningSprite::WindowGlass,
        open: true,
        ..opening(7, 0, 0.5, 1.0)
    };
    let id = window.id;
    let refused = build(line(6.0), false, vec![window]).unwrap_err();
    assert_eq!(refused, WallError::OpenWindow { opening: id });
    let message = refused.to_string();
    assert!(
        message.ends_with("is a window: open must be false, got true"),
        "{message}"
    );
}
