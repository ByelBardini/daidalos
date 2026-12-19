use uuid::Uuid;

use super::*;
use crate::document::{Color, GroupId, OpeningKind};

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).unwrap()
}

fn id(n: u128) -> OpeningId {
    OpeningId::from_uuid(Uuid::from_u128(n))
}

fn stone() -> Paint {
    Paint::Solid(Color::rgb(0x5b, 0x56, 0x4d))
}

fn opening(n: u128, segment: usize, center: f32, width: f32) -> Opening {
    Opening {
        id: id(n),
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

fn wall(points: &[(f32, f32)], closed: bool, openings: Vec<Opening>) -> Wall {
    let points = points.iter().map(|&(x, y)| point(x, y)).collect();
    let wall_id = WallId::from_uuid(Uuid::from_u128(1));
    Wall::new(
        wall_id,
        points,
        closed,
        WallThickness::DEFAULT,
        stone(),
        openings,
    )
    .unwrap()
}

fn square(openings: Vec<Opening>) -> Wall {
    wall(
        &[(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)],
        true,
        openings,
    )
}

#[test]
fn translated_moves_every_point_and_keeps_openings_in_place() {
    let original = wall(
        &[(0.0, 0.0), (6.0, 0.0)],
        false,
        vec![opening(1, 0, 0.5, 1.0)],
    );
    let moved = original.translated(2.0, -1.0).unwrap();
    assert_eq!(moved.points(), [point(2.0, -1.0), point(8.0, -1.0)]);
    assert_eq!(moved.openings(), original.openings());
}

#[test]
fn moving_a_point_keeps_the_opening_at_the_same_fraction() {
    let original = wall(
        &[(0.0, 0.0), (6.0, 0.0)],
        false,
        vec![opening(1, 0, 0.5, 1.0)],
    );
    let moved = original.with_point_moved(1, point(10.0, 0.0)).unwrap();
    assert_eq!(moved.openings()[0].center.get(), 0.5);
    assert_eq!(moved.points()[1], point(10.0, 0.0));
}

#[test]
fn moving_a_point_until_the_door_does_not_fit_is_refused_and_original_stays() {
    let original = wall(
        &[(0.0, 0.0), (6.0, 0.0)],
        false,
        vec![opening(1, 0, 0.5, 1.0)],
    );
    let refused = original.with_point_moved(1, point(0.5, 0.0)).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "opening does not fit: segment 0 is 0.5 cells long, opening needs 1"
    );
    assert_eq!(original.points()[1], point(6.0, 0.0));
}

#[test]
fn moving_a_point_that_does_not_exist_is_refused_citing_the_index() {
    let original = wall(&[(0.0, 0.0), (6.0, 0.0)], false, vec![]);
    let refused = original.with_point_moved(5, point(1.0, 1.0)).unwrap_err();
    assert_eq!(refused.to_string(), "point index must be < 2, got 5");
}

#[test]
fn inserting_a_point_sends_each_whole_opening_to_its_side_with_a_new_center() {
    let original = wall(
        &[(0.0, 0.0), (8.0, 0.0)],
        false,
        vec![opening(1, 0, 0.125, 1.0), opening(2, 0, 0.75, 2.0)],
    );
    let split = original.with_point_inserted(0, point(4.0, 0.0)).unwrap();
    let (left, right) = (&split.openings()[0], &split.openings()[1]);
    assert_eq!((left.segment, left.center.get()), (0, 0.25));
    assert_eq!((right.segment, right.center.get()), (1, 0.5));
}

#[test]
fn inserting_a_point_inside_an_opening_is_refused_citing_the_segment() {
    let original = wall(
        &[(0.0, 0.0), (8.0, 0.0)],
        false,
        vec![opening(1, 0, 0.5, 2.0)],
    );
    let refused = original
        .with_point_inserted(0, point(4.0, 0.0))
        .unwrap_err();
    assert_eq!(
        refused,
        WallEditError::OpeningCrossesNewPoint {
            segment: 0,
            opening: id(1)
        }
    );
}

#[test]
fn inserting_shifts_the_openings_of_later_segments() {
    let original = wall(
        &[(0.0, 0.0), (4.0, 0.0), (4.0, 4.0)],
        false,
        vec![opening(1, 1, 0.5, 1.0)],
    );
    let split = original.with_point_inserted(0, point(2.0, 0.0)).unwrap();
    assert_eq!(split.openings()[0].segment, 2);
    assert_eq!(split.points().len(), 4);
}

#[test]
fn inserting_in_the_closing_segment_of_a_closed_wall_appends_the_point() {
    let split = square(vec![])
        .with_point_inserted(3, point(0.0, 2.0))
        .unwrap();
    assert_eq!(split.points()[4], point(0.0, 2.0));
    assert_eq!(split.segment_count(), 5);
}

#[test]
fn inserting_in_a_segment_that_does_not_exist_is_refused() {
    let refused = square(vec![])
        .with_point_inserted(9, point(1.0, 1.0))
        .unwrap_err();
    assert_eq!(refused.to_string(), "segment index must be < 4, got 9");
}

#[test]
fn removing_an_inner_point_joins_the_segments_and_reindexes_the_openings() {
    let original = wall(
        &[(0.0, 0.0), (4.0, 0.0), (8.0, 0.0), (8.0, 4.0)],
        false,
        vec![
            opening(1, 0, 0.5, 1.0),
            opening(2, 1, 0.5, 1.0),
            opening(3, 2, 0.5, 1.0),
        ],
    );
    let joined = original.with_point_removed(1).unwrap();
    let placed: Vec<(usize, f32)> = joined
        .openings()
        .iter()
        .map(|item| (item.segment, item.center.get()))
        .collect();
    assert_eq!(placed, [(0, 0.25), (0, 0.75), (1, 0.5)]);
}

#[test]
fn removing_a_point_that_leaves_the_opening_without_room_is_refused() {
    let original = wall(
        &[(0.0, 0.0), (4.0, 0.0), (4.0, 2.0), (3.5, 0.0)],
        false,
        vec![opening(1, 1, 0.5, 1.0)],
    );
    let refused = original.with_point_removed(2).unwrap_err();
    assert!(matches!(
        refused,
        WallEditError::Wall(WallError::OpeningDoesNotFit { .. })
    ));
}

#[test]
fn removing_the_end_point_of_an_open_wall_refuses_the_opening_on_its_segment() {
    let original = wall(
        &[(0.0, 0.0), (4.0, 0.0), (8.0, 0.0)],
        false,
        vec![opening(1, 1, 0.5, 1.0)],
    );
    let refused = original.with_point_removed(2).unwrap_err();
    assert_eq!(
        refused,
        WallEditError::OpeningOnRemovedSegment {
            segment: 1,
            opening: id(1)
        }
    );
    assert_eq!(
        original.with_point_removed(0).unwrap().openings()[0].segment,
        0
    );
}

#[test]
fn removing_a_point_of_a_two_point_open_wall_is_refused() {
    let refused = wall(&[(0.0, 0.0), (6.0, 0.0)], false, vec![])
        .with_point_removed(0)
        .unwrap_err();
    assert_eq!(
        refused.to_string(),
        "wall must have >= 2 distinct points, got 1"
    );
}

#[test]
fn removing_a_point_of_a_closed_triangle_is_refused() {
    let triangle = wall(&[(0.0, 0.0), (4.0, 0.0), (0.0, 4.0)], true, vec![]);
    let refused = triangle.with_point_removed(1).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "closed wall must have >= 3 distinct points, got 2"
    );
}

#[test]
fn removing_the_first_point_of_a_closed_wall_merges_the_closing_segment() {
    let original = square(vec![opening(1, 3, 0.25, 1.0), opening(2, 0, 0.25, 1.0)]);
    let joined = original.with_point_removed(0).unwrap();
    let placed: Vec<usize> = joined.openings().iter().map(|item| item.segment).collect();
    assert_eq!(placed, [2, 2]);
    assert_eq!(joined.points()[0], point(4.0, 0.0));
}

#[test]
fn removing_the_last_point_of_a_closed_wall_merges_it_with_the_closing_segment() {
    let joined = square(vec![opening(1, 2, 0.5, 1.0)])
        .with_point_removed(3)
        .unwrap();
    assert_eq!(joined.segment_count(), 3);
    assert_eq!(joined.openings()[0].segment, 2);
}

#[test]
fn adding_replacing_and_removing_an_opening() {
    let base = wall(&[(0.0, 0.0), (6.0, 0.0)], false, vec![]);
    let added = base.with_opening_added(opening(1, 0, 0.5, 1.0)).unwrap();
    assert_eq!(added.openings().len(), 1);
    let window = Opening {
        kind: OpeningKind::Window,
        sprite: OpeningSprite::WindowGlass,
        ..opening(1, 0, 0.25, 2.0)
    };
    let replaced = added.with_opening_replaced(id(1), window.clone()).unwrap();
    assert_eq!(replaced.openings(), [window]);
    let removed = replaced.with_opening_removed(id(1)).unwrap();
    assert_eq!(removed.openings(), []);
}

#[test]
fn replacing_or_removing_an_unknown_opening_is_refused_citing_both_ids() {
    let base = wall(&[(0.0, 0.0), (6.0, 0.0)], false, vec![]);
    let expected = format!("opening {} not found in wall {}", id(9), base.id());
    let replaced = base
        .with_opening_replaced(id(9), opening(9, 0, 0.5, 1.0))
        .unwrap_err();
    assert_eq!(replaced.to_string(), expected);
    assert_eq!(
        base.with_opening_removed(id(9)).unwrap_err().to_string(),
        expected
    );
}

#[test]
fn adding_an_opening_over_another_is_refused() {
    let base = wall(
        &[(0.0, 0.0), (6.0, 0.0)],
        false,
        vec![opening(1, 0, 0.5, 2.0)],
    );
    let refused = base
        .with_opening_added(opening(2, 0, 0.5, 1.0))
        .unwrap_err();
    assert!(matches!(
        refused,
        WallEditError::Wall(WallError::OverlappingOpenings { .. })
    ));
}

#[test]
fn style_changes_thickness_and_paint_and_keeps_the_rest() {
    let base = wall(
        &[(0.0, 0.0), (6.0, 0.0)],
        false,
        vec![opening(1, 0, 0.5, 1.0)],
    );
    let thick = WallThickness::new(0.5).unwrap();
    let paint = Paint::Solid(Color::rgb(1, 2, 3));
    let styled = base.with_style(thick, paint.clone()).unwrap();
    assert_eq!((styled.thickness(), styled.paint()), (thick, &paint));
    assert_eq!(styled.points(), base.points());
    assert_eq!(styled.openings(), base.openings());
}

#[test]
fn drag_span_uses_the_slot_of_the_geometry() {
    let base = wall(&[(0.0, 0.0), (6.0, 0.0)], false, vec![]);
    let span = OpeningSpan::from_drag(&base, 0, 2.0, 4.0, true).unwrap();
    assert_eq!(
        (span.segment, span.center.get(), span.width.get()),
        (0, 0.5, 2.0)
    );
    let door = span.into_opening(id(7), OpeningKind::Window);
    assert_eq!(
        (door.id, door.kind, door.width.get()),
        (id(7), OpeningKind::Window, 2.0)
    );
    assert!(base.with_opening_added(door).is_ok());
}

#[test]
fn drag_span_is_none_for_a_missing_segment() {
    let base = wall(&[(0.0, 0.0), (6.0, 0.0)], false, vec![]);
    assert_eq!(OpeningSpan::from_drag(&base, 3, 1.0, 2.0, true), None);
}

/// Parede agrupada em L, com uma porta no primeiro segmento.
fn grouped_corner() -> Wall {
    let corner = [(0.0, 0.0), (6.0, 0.0), (6.0, 6.0)];
    let group = GroupId::from_uuid(Uuid::from_u128(9));
    wall(&corner, false, vec![opening(1, 0, 0.5, 1.0)]).with_group(Some(group))
}

fn assert_group_kept<const N: usize>(edited: [(&str, Result<Wall, WallEditError>); N]) {
    for (name, edited) in edited {
        assert_eq!(edited.unwrap().group(), grouped_corner().group(), "{name}");
    }
}

#[test]
fn moving_and_reshaping_a_grouped_wall_keeps_the_group() {
    let wall = grouped_corner();
    assert!(wall.group().is_some());
    assert_group_kept([
        ("translated", wall.translated(1.0, 1.0)),
        ("point moved", wall.with_point_moved(2, point(6.0, 8.0))),
        (
            "point inserted",
            wall.with_point_inserted(1, point(6.0, 3.0)),
        ),
        ("point removed", wall.with_point_removed(2)),
    ]);
}

#[test]
fn changing_openings_and_style_of_a_grouped_wall_keeps_the_group() {
    let wall = grouped_corner();
    let style = wall.with_style(WallThickness::DEFAULT, wall.paint().clone());
    let moved = opening(1, 0, 0.6, 1.0);
    assert_group_kept([
        (
            "opening added",
            wall.with_opening_added(opening(2, 1, 0.5, 1.0)),
        ),
        ("opening replaced", wall.with_opening_replaced(id(1), moved)),
        ("opening removed", wall.with_opening_removed(id(1))),
        ("style", style),
    ]);
}

/// Porta com os quatro campos fora do padrão.
fn decorated(n: u128, segment: usize, center: f32) -> Opening {
    Opening {
        sprite: OpeningSprite::DoorGrate,
        open: true,
        flip_x: true,
        flip_y: true,
        ..opening(n, segment, center, 1.0)
    }
}

fn looks(wall: &Wall) -> (OpeningSprite, bool, bool, bool) {
    let found = &wall.openings()[0];
    (found.sprite, found.open, found.flip_x, found.flip_y)
}

#[test]
fn inserting_removing_and_translating_keep_sprite_open_and_mirrors() {
    let original = wall(
        &[(0.0, 0.0), (6.0, 0.0), (6.0, 6.0)],
        false,
        vec![decorated(1, 1, 0.5)],
    );
    let expected = (OpeningSprite::DoorGrate, true, true, true);
    let inserted = original.with_point_inserted(0, point(3.0, 0.0)).unwrap();
    assert_eq!(looks(&inserted), expected);
    let removed = inserted.with_point_removed(1).unwrap();
    assert_eq!(looks(&removed), expected);
    let moved = removed.translated(1.0, 1.0).unwrap();
    assert_eq!(looks(&moved), expected);
}

#[test]
fn a_dragged_opening_is_born_with_the_default_sprite_of_its_kind() {
    let base = wall(&[(0.0, 0.0), (6.0, 0.0)], false, vec![]);
    let span = OpeningSpan::from_drag(&base, 0, 2.0, 4.0, true).unwrap();
    let window = span.into_opening(id(1), OpeningKind::Window);
    assert_eq!(window.sprite, OpeningSprite::WindowGlass);
    assert!(!window.open && !window.flip_x && !window.flip_y);
}
