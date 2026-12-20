use uuid::Uuid;

use super::{opening_gap, wall_pieces};
use crate::document::{
    Color, Opening, OpeningId, OpeningKind, OpeningSprite, OpeningWidth, Paint, SegmentFraction,
    Wall, WallId, WallThickness,
};
use crate::geometry::WorldPoint;

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).expect("coordenada finita de teste")
}

fn opening(n: u128, segment: usize, center: f32, width: f32) -> Opening {
    Opening {
        id: OpeningId::from_uuid(Uuid::from_u128(n)),
        kind: OpeningKind::Door,
        segment,
        center: SegmentFraction::new(center).expect("fração de teste"),
        width: OpeningWidth::new(width).expect("largura de teste"),
        sprite: OpeningSprite::DoorWood,
        open: false,
        flip_x: false,
        flip_y: false,
    }
}

fn wall(points: &[(f32, f32)], closed: bool, openings: Vec<Opening>) -> Wall {
    Wall::new(
        WallId::from_uuid(Uuid::from_u128(1)),
        points.iter().map(|&(x, y)| point(x, y)).collect(),
        closed,
        WallThickness::DEFAULT,
        Paint::Solid(Color::rgb(0x5b, 0x56, 0x4d)),
        openings,
    )
    .expect("parede de teste válida")
}

fn pts(points: &[(f32, f32)]) -> Vec<WorldPoint> {
    points.iter().map(|&(x, y)| point(x, y)).collect()
}

#[test]
fn door_in_the_middle_splits_a_straight_wall_in_two() {
    let w = wall(
        &[(0.0, 0.0), (6.0, 0.0)],
        false,
        vec![opening(2, 0, 0.5, 1.0)],
    );
    assert_eq!(
        wall_pieces(&w),
        vec![
            pts(&[(0.0, 0.0), (2.5, 0.0)]),
            pts(&[(3.5, 0.0), (6.0, 0.0)])
        ]
    );
}

#[test]
fn window_on_the_second_segment_keeps_the_corner_in_the_first_piece() {
    let w = wall(
        &[(0.0, 0.0), (4.0, 0.0), (4.0, 3.0)],
        false,
        vec![opening(2, 1, 0.5, 1.0)],
    );
    assert_eq!(
        wall_pieces(&w),
        vec![
            pts(&[(0.0, 0.0), (4.0, 0.0), (4.0, 1.0)]),
            pts(&[(4.0, 2.0), (4.0, 3.0)])
        ]
    );
}

#[test]
fn opening_flush_with_the_segment_start_leaves_one_piece() {
    let w = wall(
        &[(0.0, 0.0), (6.0, 0.0)],
        false,
        vec![opening(2, 0, 1.0 / 6.0, 2.0)],
    );
    assert_eq!(wall_pieces(&w), vec![pts(&[(2.0, 0.0), (6.0, 0.0)])]);
}

#[test]
fn two_openings_on_one_segment_make_three_pieces() {
    let w = wall(
        &[(0.0, 0.0), (8.0, 0.0)],
        false,
        vec![opening(3, 0, 0.75, 1.0), opening(2, 0, 0.25, 1.0)],
    );
    assert_eq!(
        wall_pieces(&w),
        vec![
            pts(&[(0.0, 0.0), (1.5, 0.0)]),
            pts(&[(2.5, 0.0), (5.5, 0.0)]),
            pts(&[(6.5, 0.0), (8.0, 0.0)])
        ]
    );
}

#[test]
fn closed_wall_with_opening_on_last_segment_joins_pieces_at_the_closing_corner() {
    let w = wall(
        &[(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)],
        true,
        vec![opening(2, 3, 0.5, 1.0)],
    );
    assert_eq!(
        wall_pieces(&w),
        vec![pts(&[
            (0.0, 1.5),
            (0.0, 0.0),
            (4.0, 0.0),
            (4.0, 4.0),
            (0.0, 4.0),
            (0.0, 2.5)
        ])]
    );
}

#[test]
fn wall_without_openings_is_one_piece_with_its_points() {
    let open = wall(&[(0.0, 0.0), (4.0, 0.0), (4.0, 3.0)], false, vec![]);
    assert_eq!(
        wall_pieces(&open),
        vec![pts(&[(0.0, 0.0), (4.0, 0.0), (4.0, 3.0)])]
    );
}

#[test]
fn closed_wall_without_openings_repeats_the_first_point_at_the_end() {
    let w = wall(&[(0.0, 0.0), (4.0, 0.0), (4.0, 4.0)], true, vec![]);
    assert_eq!(
        wall_pieces(&w),
        vec![pts(&[(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 0.0)])]
    );
}

#[test]
fn same_wall_gives_the_same_pieces() {
    let w = wall(
        &[(0.0, 0.0), (6.0, 0.0)],
        false,
        vec![opening(2, 0, 0.5, 1.0)],
    );
    assert_eq!(wall_pieces(&w), wall_pieces(&w));
}

#[test]
fn opening_gap_is_the_stretch_the_pieces_leave_out() {
    let door = opening(2, 1, 0.5, 1.0);
    let w = wall(
        &[(0.0, 0.0), (4.0, 0.0), (4.0, 3.0)],
        false,
        vec![door.clone()],
    );
    assert_eq!(
        opening_gap(&w, &door),
        Some((point(4.0, 1.0), point(4.0, 2.0)))
    );
}

#[test]
fn opening_on_a_missing_segment_has_no_gap() {
    let w = wall(&[(0.0, 0.0), (4.0, 0.0)], false, Vec::new());
    assert_eq!(opening_gap(&w, &opening(2, 1, 0.5, 1.0)), None);
}
