use uuid::Uuid;

use super::*;
use crate::document::{
    Color, GroupId, OpeningKind, OpeningSprite, OpeningWidth, Paint, SegmentFraction, WallThickness,
};

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).unwrap()
}

fn wall_id(n: u128) -> WallId {
    WallId::from_uuid(Uuid::from_u128(n))
}

fn door(n: u128, segment: usize, center: f32, width: f32) -> Opening {
    Opening {
        id: OpeningId::from_uuid(Uuid::from_u128(n)),
        kind: OpeningKind::Door,
        segment,
        center: SegmentFraction::new(center).unwrap(),
        width: OpeningWidth::new(width).unwrap(),
        sprite: OpeningSprite::DoorGrate,
        open: true,
        flip_x: true,
        flip_y: true,
    }
}

fn wall(points: &[(f32, f32)], closed: bool, openings: Vec<Opening>) -> Wall {
    let points = points.iter().map(|&(x, y)| point(x, y)).collect();
    let paint = Paint::Solid(Color::rgb(1, 2, 3));
    let thickness = WallThickness::new(0.5).unwrap();
    Wall::new(wall_id(1), points, closed, thickness, paint, openings).unwrap()
}

fn straight(openings: Vec<Opening>) -> Wall {
    wall(&[(0.0, 0.0), (10.0, 0.0)], false, openings)
}

fn square() -> Wall {
    wall(
        &[(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)],
        true,
        vec![],
    )
}

fn cut(wall: &Wall, path: &[(f32, f32)], width: f32, keep: &[Opening]) -> Option<Vec<Wall>> {
    let path: Vec<_> = path.iter().map(|&(x, y)| point(x, y)).collect();
    let mut next = 100;
    wall.cut(&path, BrushWidth::new(width).unwrap(), keep, || {
        next += 1;
        wall_id(next)
    })
}

fn assert_points(wall: &Wall, expected: &[(f32, f32)]) {
    let points = wall.points();
    let found: Vec<_> = points.iter().map(|point| (point.x(), point.y())).collect();
    let near = found.len() == expected.len()
        && (found.iter().zip(expected))
            .all(|(got, want)| (got.0 - want.0).abs() < 1e-3 && (got.1 - want.1).abs() < 1e-3);
    assert!(near, "points {found:?} != {expected:?}");
}

fn assert_opening(found: &Opening, original: &Opening, segment: usize, center: f32) {
    assert!(
        (found.center.get() - center).abs() < 1e-3,
        "{found:?} != {center}"
    );
    let expected = Opening {
        segment,
        center: found.center,
        ..original.clone()
    };
    assert_eq!(*found, expected);
}

#[test]
fn click_in_the_middle_leaves_two_pieces_and_only_the_first_keeps_the_id() {
    let pieces = cut(&straight(vec![]), &[(5.0, 0.0)], 1.0, &[]).unwrap();
    assert_eq!(pieces.len(), 2);
    assert_points(&pieces[0], &[(0.0, 0.0), (4.5, 0.0)]);
    assert_points(&pieces[1], &[(5.5, 0.0), (10.0, 0.0)]);
    assert_eq!((pieces[0].id(), pieces[1].id()), (wall_id(1), wall_id(101)));
}

#[test]
fn drag_across_the_wall_cuts_between_its_two_points() {
    let pieces = cut(&straight(vec![]), &[(5.0, -30.0), (5.0, 30.0)], 1.0, &[]).unwrap();
    assert_points(&pieces[0], &[(0.0, 0.0), (4.5, 0.0)]);
    assert_points(&pieces[1], &[(5.5, 0.0), (10.0, 0.0)]);
}

#[test]
fn path_beside_the_wall_cuts_only_the_stretch_within_half_the_width() {
    let pieces = cut(&straight(vec![]), &[(5.0, 0.3)], 1.0, &[]).unwrap();
    assert_points(&pieces[0], &[(0.0, 0.0), (4.6, 0.0)]);
    assert_points(&pieces[1], &[(5.4, 0.0), (10.0, 0.0)]);
}

#[test]
fn click_at_the_end_shortens_the_wall() {
    let pieces = cut(&straight(vec![]), &[(10.0, 0.0)], 2.0, &[]).unwrap();
    assert_eq!(pieces.len(), 1);
    assert_points(&pieces[0], &[(0.0, 0.0), (9.0, 0.0)]);
}

#[test]
fn drag_along_the_whole_wall_leaves_nothing() {
    let pieces = cut(&straight(vec![]), &[(0.0, 0.0), (10.0, 0.0)], 0.5, &[]);
    assert_eq!(pieces, Some(vec![]));
}

#[test]
fn path_far_away_touching_the_edge_or_empty_cuts_nothing() {
    assert_eq!(cut(&straight(vec![]), &[(5.0, 3.0)], 1.0, &[]), None);
    assert_eq!(cut(&straight(vec![]), &[(5.0, 0.5)], 1.0, &[]), None);
    assert_eq!(cut(&straight(vec![]), &[], 1.0, &[]), None);
}

#[test]
fn closed_wall_cut_once_becomes_one_open_wall_through_the_closing_point() {
    let pieces = cut(&square(), &[(2.0, 0.0)], 1.0, &[]).unwrap();
    assert_eq!(pieces.len(), 1);
    assert!(!pieces[0].is_closed());
    let expected = [
        (2.5, 0.0),
        (4.0, 0.0),
        (4.0, 4.0),
        (0.0, 4.0),
        (0.0, 0.0),
        (1.5, 0.0),
    ];
    assert_points(&pieces[0], &expected);
}

#[test]
fn closed_wall_cut_at_the_closing_point_has_no_piece_through_it() {
    let pieces = cut(&square(), &[(0.0, 0.0)], 1.0, &[]).unwrap();
    assert_eq!(pieces.len(), 1);
    let expected = [(0.5, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0), (0.0, 0.5)];
    assert_points(&pieces[0], &expected);
}

#[test]
fn closed_wall_cut_twice_leaves_two_open_walls() {
    let pieces = cut(&square(), &[(2.0, -1.0), (2.0, 5.0)], 1.0, &[]).unwrap();
    assert_eq!(pieces.len(), 2);
    assert_points(
        &pieces[0],
        &[(2.5, 0.0), (4.0, 0.0), (4.0, 4.0), (2.5, 4.0)],
    );
    assert_points(
        &pieces[1],
        &[(1.5, 4.0), (0.0, 4.0), (0.0, 0.0), (1.5, 0.0)],
    );
}

#[test]
fn piece_shorter_than_a_quarter_cell_is_discarded_and_the_id_passes_on() {
    let pieces = cut(&straight(vec![]), &[(0.7, 0.0)], 1.0, &[]).unwrap();
    assert_eq!(pieces.len(), 1);
    assert_points(&pieces[0], &[(1.2, 0.0), (10.0, 0.0)]);
    assert_eq!(pieces[0].id(), wall_id(1));
}

#[test]
fn openings_follow_their_piece_and_segment_at_the_same_world_place() {
    let openings = [
        door(1, 0, 0.2, 1.0),
        door(2, 0, 0.8, 1.0),
        door(3, 1, 0.5, 2.0),
    ];
    let elbow = [(0.0, 0.0), (6.0, 0.0), (6.0, 6.0)];
    let pieces = cut(
        &wall(&elbow, false, openings.to_vec()),
        &[(3.0, 0.0)],
        1.0,
        &[],
    )
    .unwrap();
    assert_points(&pieces[1], &[(3.5, 0.0), (6.0, 0.0), (6.0, 6.0)]);
    assert_eq!(pieces[0].openings().len(), 1);
    assert_opening(&pieces[0].openings()[0], &openings[0], 0, 0.48);
    assert_eq!(pieces[1].openings().len(), 2);
    assert_opening(&pieces[1].openings()[0], &openings[1], 0, 0.52);
    assert_opening(&pieces[1].openings()[1], &openings[2], 1, 0.5);
}

#[test]
fn opening_on_the_wrapped_part_of_a_closed_wall_keeps_its_world_place() {
    let openings = vec![door(1, 0, 0.125, 0.5)];
    let closed = wall(
        &[(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)],
        true,
        openings.clone(),
    );
    let pieces = cut(&closed, &[(2.0, 0.0)], 1.0, &[]).unwrap();
    assert_opening(&pieces[0].openings()[0], &openings[0], 4, 1.0 / 3.0);
}

#[test]
fn opening_partly_cut_without_being_kept_is_lost() {
    let original = straight(vec![door(1, 0, 0.5, 2.0)]);
    let pieces = cut(&original, &[(4.0, 0.0)], 1.0, &[]).unwrap();
    assert!(pieces.iter().all(|piece| piece.openings().is_empty()));
}

#[test]
fn drag_inside_a_kept_gap_cuts_nothing() {
    let kept = door(1, 0, 0.5, 2.0);
    let original = straight(vec![kept.clone()]);
    assert_eq!(
        cut(&original, &[(5.0, 0.0)], 1.0, std::slice::from_ref(&kept)),
        None
    );
}

#[test]
fn kept_gap_stays_whole_while_the_wall_around_it_is_cut() {
    let kept = door(1, 0, 0.5, 2.0);
    let original = straight(vec![kept.clone()]);
    let pieces = cut(&original, &[(5.0, 0.0)], 3.0, std::slice::from_ref(&kept)).unwrap();
    assert_eq!(pieces.len(), 3);
    assert_points(&pieces[1], &[(4.0, 0.0), (6.0, 0.0)]);
    assert_opening(&pieces[1].openings()[0], &kept, 0, 0.5);
}

#[test]
fn gap_of_an_opening_already_removed_from_the_wall_is_still_kept() {
    let pieces = cut(
        &straight(vec![]),
        &[(5.0, 0.0)],
        3.0,
        &[door(1, 0, 0.5, 2.0)],
    )
    .unwrap();
    assert_eq!(pieces.len(), 3);
    assert_points(&pieces[1], &[(4.0, 0.0), (6.0, 0.0)]);
    assert_eq!(pieces[1].openings(), []);
}

#[test]
fn every_piece_keeps_thickness_paint_and_group() {
    let group = Some(GroupId::from_uuid(Uuid::from_u128(9)));
    let original = straight(vec![]).with_group(group);
    let pieces = cut(&original, &[(5.0, 0.0)], 1.0, &[]).unwrap();
    for piece in &pieces {
        assert_eq!(piece.thickness(), original.thickness());
        assert_eq!(piece.paint(), original.paint());
        assert_eq!(piece.group(), group);
    }
    assert_eq!(pieces.len(), 2);
}

#[test]
fn openings_under_lists_only_the_gaps_the_path_reaches() {
    let original = straight(vec![door(1, 0, 0.2, 1.0), door(2, 0, 0.8, 1.0)]);
    let under = |x: f32| original.openings_under(&[point(x, 0.0)], BrushWidth::new(1.0).unwrap());
    assert_eq!(under(2.9), [OpeningId::from_uuid(Uuid::from_u128(1))]);
    assert_eq!(under(7.1), [OpeningId::from_uuid(Uuid::from_u128(2))]);
    assert_eq!(under(5.0), []);
    assert_eq!(under(3.0), []);
}

#[test]
fn click_on_a_vertex_takes_from_both_segments() {
    let pieces = cut(&square(), &[(4.0, 0.0)], 1.0, &[]).unwrap();
    assert_eq!(pieces.len(), 1);
    let expected = [(4.0, 0.5), (4.0, 4.0), (0.0, 4.0), (0.0, 0.0), (3.5, 0.0)];
    assert_points(&pieces[0], &expected);
}
