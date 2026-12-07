use uuid::Uuid;

use super::{nearest_segment, slot_along};
use crate::document::{Color, Paint, Wall, WallId, WallSegment, WallThickness};
use crate::geometry::WorldPoint;

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).expect("coordenada finita de teste")
}

fn wall(points: &[(f32, f32)]) -> Wall {
    Wall::new(
        WallId::from_uuid(Uuid::from_u128(1)),
        points.iter().map(|&(x, y)| point(x, y)).collect(),
        false,
        WallThickness::DEFAULT,
        Paint::Solid(Color::rgb(0x5b, 0x56, 0x4d)),
        vec![],
    )
    .expect("parede de teste válida")
}

fn segment(length: f32) -> WallSegment {
    WallSegment {
        start: point(0.0, 0.0),
        end: point(length, 0.0),
    }
}

fn slot(length: f32, from: f32, to: f32, snap: bool) -> (f32, f32) {
    let slot = slot_along(segment(length), from, to, snap).expect("segmento comporta a abertura");
    (slot.center.get() * length, slot.width.get())
}

#[test]
fn point_near_a_wall_hits_its_segment_with_distance_and_fraction() {
    let walls = [wall(&[(0.0, 0.0), (4.0, 0.0)])];
    let hit = nearest_segment(&walls, point(2.0, 0.15), 0.3).expect("dentro do alcance");
    assert_eq!((hit.wall_index, hit.segment), (0, 0));
    assert!((hit.distance - 0.15).abs() < 1e-6);
    assert!((hit.fraction.get() - 0.5).abs() < 1e-6);
}

#[test]
fn point_beyond_the_reach_hits_nothing() {
    let walls = [wall(&[(0.0, 0.0), (4.0, 0.0)])];
    assert_eq!(nearest_segment(&walls, point(2.0, 0.5), 0.3), None);
}

#[test]
fn nearer_segment_of_a_corner_wins() {
    let walls = [wall(&[(0.0, 0.0), (4.0, 0.0), (4.0, 4.0)])];
    let hit = nearest_segment(&walls, point(3.9, 1.0), 0.5).expect("dentro do alcance");
    assert_eq!(hit.segment, 1);
}

#[test]
fn tie_at_a_corner_goes_to_the_lower_segment_index() {
    let walls = [wall(&[(0.0, 0.0), (4.0, 0.0), (4.0, 4.0)])];
    let hit = nearest_segment(&walls, point(5.0, -1.0), 2.0).expect("dentro do alcance");
    assert_eq!(hit.segment, 0);
}

#[test]
fn drag_snaps_to_half_steps_and_centers_on_the_span() {
    assert_eq!(slot(6.0, 1.2, 3.1, true), (2.0, 2.0));
}

#[test]
fn dragging_backwards_keeps_the_anchor() {
    assert_eq!(slot(6.0, 4.0, 2.0, true), (3.0, 2.0));
}

#[test]
fn drag_below_the_minimum_gets_half_a_cell() {
    assert_eq!(slot(6.0, 2.0, 2.1, true), (2.25, 0.5));
}

#[test]
fn drag_over_the_maximum_stops_at_four_cells() {
    assert_eq!(slot(10.0, 1.0, 8.0, true), (3.0, 4.0));
}

#[test]
fn drag_past_the_segment_end_locks_at_the_end() {
    assert_eq!(slot(6.0, 4.0, 9.0, true), (5.0, 2.0));
}

#[test]
fn click_without_drag_gives_one_cell_centered_on_the_snapped_point() {
    assert_eq!(slot(6.0, 2.9, 2.9, true), (3.0, 1.0));
}

#[test]
fn click_near_the_start_slides_inside_the_segment() {
    assert_eq!(slot(6.0, 0.25, 0.25, false), (0.5, 1.0));
}

#[test]
fn snap_off_keeps_the_raw_distances() {
    let (center, width) = slot(6.0, 1.25, 2.75, false);
    assert!((center - 2.0).abs() < 1e-6 && (width - 1.5).abs() < 1e-6);
}

#[test]
fn segment_shorter_than_the_minimum_takes_no_opening() {
    assert_eq!(slot_along(segment(0.4), 0.0, 0.4, true), None);
}

#[test]
fn same_input_gives_the_same_slot() {
    assert_eq!(
        slot_along(segment(6.0), 1.2, 3.1, true),
        slot_along(segment(6.0), 1.2, 3.1, true)
    );
}
