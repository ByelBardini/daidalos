use daidalos_core::document::{
    Color, OpeningId, OpeningSprite, OpeningWidth, Paint, SegmentFraction, WallId, WallThickness,
};
use daidalos_core::geometry::PixelsPerCell;
use uuid::Uuid;

use super::*;

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).expect("finite")
}

fn door(along_cells: f32) -> Opening {
    Opening {
        id: OpeningId::from_uuid(Uuid::from_u128(7)),
        kind: OpeningKind::Door,
        segment: 0,
        center: SegmentFraction::new(along_cells / 8.0).expect("fraction"),
        width: OpeningWidth::DEFAULT,
        sprite: OpeningSprite::DoorWood,
        open: false,
        flip_x: false,
        flip_y: false,
    }
}

/// De (0,0) a (8,0) a (8,4), aberta.
fn wall(openings: Vec<Opening>) -> Wall {
    Wall::new(
        WallId::from_uuid(Uuid::from_u128(1)),
        vec![point(0.0, 0.0), point(8.0, 0.0), point(8.0, 4.0)],
        false,
        WallThickness::DEFAULT,
        Paint::Solid(Color::rgb(0, 0, 0)),
        openings,
    )
    .expect("valid wall")
}

#[test]
fn only_a_single_selected_wall_has_handles() {
    let walls = [wall(Vec::new())];
    let mut selected = WallSelection {
        walls: vec![walls[0].id()],
        openings: Vec::new(),
    };
    assert!(handled_wall(&walls, &selected).is_some());
    selected.openings.push(door(4.0).id);
    assert_eq!(handled_wall(&walls, &selected), None);
    assert_eq!(handled_wall(&walls, &WallSelection::default()), None);
    assert_eq!(midpoints(&walls[0]), vec![point(4.0, 0.0), point(8.0, 2.0)]);
}

#[test]
fn a_vertex_is_caught_within_6_screen_pixels() {
    let camera = Camera::new(point(0.0, 0.0), PixelsPerCell::DEFAULT);
    let at = |x: f32| ScreenPoint::new(x, 0.0).expect("finite");
    assert_eq!(vertex_under(&wall(Vec::new()), camera, at(566.0)), Some(1));
    assert_eq!(vertex_under(&wall(Vec::new()), camera, at(567.0)), None);
}

#[test]
fn dragging_a_vertex_with_snap_moves_it() {
    let mut drag = VertexDrag::new(wall(Vec::new()), 1);
    drag.drag(point(9.1, 0.9), true);
    let moved = drag.release().expect("valid").expect("changed");
    assert_eq!(moved.points()[1], point(9.0, 1.0));
}

#[test]
fn dragging_past_the_door_limit_locks_the_preview_and_refuses_on_release() {
    let mut drag = VertexDrag::new(wall(vec![door(4.0)]), 1);
    drag.drag(point(2.0, 0.0), true);
    drag.drag(point(0.5, 0.0), true);
    assert_eq!(drag.preview().points()[1], point(2.0, 0.0));
    let refusal = drag.release().expect_err("the door does not fit");
    assert_eq!(
        refusal,
        VertexRefusal::DoesNotFit {
            kind: OpeningKind::Door,
            needed: 1.0,
            length: 0.5,
        }
    );
}

#[test]
fn double_click_near_the_middle_splits_there_and_the_door_follows_its_side() {
    let near_middle = point(4.04, 0.0);
    let split = split_at(&wall(vec![door(6.0)]), near_middle, 6.0 / 70.0)
        .expect("on the wall")
        .expect("valid");
    assert_eq!(split.points()[1], point(4.0, 0.0));
    assert_eq!(split.openings()[0].segment, 1);
}

#[test]
fn splitting_across_a_door_is_refused_and_off_the_wall_does_nothing() {
    let refused = split_at(&wall(vec![door(4.0)]), point(4.0, 0.0), 0.1);
    let crosses = VertexRefusal::CrossesOpening {
        kind: OpeningKind::Door,
    };
    assert_eq!(refused, Some(Err(crosses)));
    assert_eq!(split_at(&wall(Vec::new()), point(4.0, 2.0), 0.1), None);
}

#[test]
fn removing_a_vertex_keeps_at_least_two() {
    let two = without_vertex(&wall(Vec::new()), 1).expect("3 points");
    assert_eq!(two.points(), &[point(0.0, 0.0), point(8.0, 4.0)]);
    assert_eq!(
        without_vertex(&two, 0),
        Err(VertexRefusal::TooFewPoints { needed: 2 })
    );
}
