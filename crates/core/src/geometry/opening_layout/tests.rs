use uuid::Uuid;

use super::*;
use crate::document::{
    Color, OpeningId, OpeningKind, OpeningWidth, Paint, SegmentFraction, WallId, WallThickness,
};

const THICKNESS: f32 = 0.24;
/// Meia altura do sprite: (0,24 + 0,36) / 2.
const HALF: f32 = 0.3;

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).unwrap()
}

fn door(width: f32) -> Opening {
    Opening {
        id: OpeningId::from_uuid(Uuid::from_u128(2)),
        kind: OpeningKind::Door,
        segment: 0,
        center: SegmentFraction::MIDDLE,
        width: OpeningWidth::new(width).unwrap(),
        sprite: OpeningSprite::DoorWood,
        open: false,
        flip_x: false,
        flip_y: false,
    }
}

fn layout_on(from: (f32, f32), to: (f32, f32), opening: &Opening) -> OpeningLayout {
    let wall = Wall::new(
        WallId::from_uuid(Uuid::from_u128(1)),
        vec![point(from.0, from.1), point(to.0, to.1)],
        false,
        WallThickness::new(THICKNESS).unwrap(),
        Paint::Solid(Color::rgb(0, 0, 0)),
        vec![opening.clone()],
    )
    .unwrap();
    opening_layout(&wall, opening).unwrap()
}

/// Segmento de `(0, 0)` a `(6, 0)`: o vão de 1 célula vai de 2,5 a 3,5.
fn layout(opening: &Opening) -> OpeningLayout {
    layout_on((0.0, 0.0), (6.0, 0.0), opening)
}

fn assert_point(found: WorldPoint, expected: (f32, f32)) {
    let near = (found.x() - expected.0).abs() < 1e-4 && (found.y() - expected.1).abs() < 1e-4;
    assert!(near, "{found:?} != {expected:?}");
}

/// Onde caem o começo e o fim da fatia no eixo da folha (`v` = 0,5).
fn assert_axis(slice: SpriteSlice, start: (f32, f32), end: (f32, f32)) {
    assert_point(slice.at(0.0, 0.5).unwrap(), start);
    assert_point(slice.at(1.0, 0.5).unwrap(), end);
}

fn sources(layout: &OpeningLayout) -> Vec<(f32, f32)> {
    layout
        .slices
        .iter()
        .map(|slice| (slice.from, slice.to))
        .collect()
}

#[test]
fn gap_of_one_cell_has_three_slices_with_caps_of_a_quarter() {
    let found = layout(&door(1.0));
    assert_eq!(sources(&found), [(0.0, 0.25), (0.25, 0.75), (0.75, 1.0)]);
    assert_axis(found.slices[0], (2.5, 0.0), (2.75, 0.0));
    assert_axis(found.slices[1], (2.75, 0.0), (3.25, 0.0));
    assert_axis(found.slices[2], (3.25, 0.0), (3.5, 0.0));
}

#[test]
fn sprite_is_the_wall_thickness_plus_0_36_high_with_the_image_bottom_on_the_positive_normal() {
    let first = layout(&door(1.0)).slices[0];
    assert_point(first.at(0.0, 0.0).unwrap(), (2.5, -HALF));
    assert_point(first.at(0.0, 1.0).unwrap(), (2.5, HALF));
}

#[test]
fn gap_of_half_a_cell_omits_the_empty_middle() {
    let found = layout(&door(0.5));
    assert_eq!(sources(&found), [(0.0, 0.25), (0.75, 1.0)]);
    assert_axis(found.slices[1], (3.0, 0.0), (3.25, 0.0));
}

#[test]
fn gap_of_four_cells_stretches_only_the_middle() {
    let found = layout(&door(4.0));
    assert_axis(found.slices[0], (1.0, 0.0), (1.25, 0.0));
    assert_axis(found.slices[1], (1.25, 0.0), (4.75, 0.0));
    assert_axis(found.slices[2], (4.75, 0.0), (5.0, 0.0));
}

#[test]
fn flip_x_takes_the_hinge_to_the_other_end() {
    let mut mirrored = door(1.0);
    mirrored.flip_x = true;
    let first = layout(&mirrored).slices[0];
    assert_axis(first, (3.5, 0.0), (3.25, 0.0));
    assert_point(first.at(0.0, 1.0).unwrap(), (3.5, HALF));
}

#[test]
fn flip_y_puts_the_image_bottom_on_the_negative_normal() {
    let mut mirrored = door(1.0);
    mirrored.flip_y = true;
    let first = layout(&mirrored).slices[0];
    assert_point(first.at(0.0, 1.0).unwrap(), (2.5, -HALF));
}

#[test]
fn open_door_turns_90_degrees_at_the_hinge_toward_the_side_it_opens() {
    // (flip_x, flip_y, dobradiça, ponta da folha aberta, baixo da imagem na dobradiça)
    const CASES: [(bool, bool, f32, f32, f32); 4] = [
        (false, false, 2.5, 1.0, 2.5 - HALF),
        (true, false, 3.5, 1.0, 3.5 + HALF),
        (false, true, 2.5, -1.0, 2.5 - HALF),
        (true, true, 3.5, -1.0, 3.5 + HALF),
    ];
    for (flip_x, flip_y, hinge, tip, bottom) in CASES {
        let mut open = door(1.0);
        (open.open, open.flip_x, open.flip_y) = (true, flip_x, flip_y);
        let found = layout(&open);
        assert_axis(found.slices[0], (hinge, 0.0), (hinge, tip / 4.0));
        assert_axis(found.slices[2], (hinge, tip * 0.75), (hinge, tip));
        assert_point(found.slices[0].at(0.0, 1.0).unwrap(), (bottom, 0.0));
    }
}

#[test]
fn double_door_is_two_mirrored_leaves_of_half_the_gap() {
    let mut double = door(2.0);
    double.sprite = OpeningSprite::DoorDouble;
    let found = layout(&double);
    let thirds = [(0.0, 0.25), (0.25, 0.75), (0.75, 1.0)];
    assert_eq!(sources(&found), [thirds, thirds].concat());
    assert_axis(found.slices[0], (2.0, 0.0), (2.25, 0.0));
    assert_axis(found.slices[3], (4.0, 0.0), (3.75, 0.0));
    assert_axis(found.slices[5], (3.25, 0.0), (3.0, 0.0));
}

#[test]
fn open_double_door_opens_both_leaves_to_the_same_side() {
    let mut double = door(2.0);
    (double.sprite, double.open) = (OpeningSprite::DoorDouble, true);
    let found = layout(&double);
    assert_axis(found.slices[2], (2.0, 0.75), (2.0, 1.0));
    assert_axis(found.slices[5], (4.0, 0.75), (4.0, 1.0));
}

#[test]
fn vertical_segment_turns_the_layout_with_it() {
    let found = layout_on((1.0, 0.0), (1.0, 6.0), &door(1.0));
    assert_axis(found.slices[0], (1.0, 2.5), (1.0, 2.75));
    assert_point(found.slices[0].at(0.0, 1.0).unwrap(), (1.0 - HALF, 2.5));
}

#[test]
fn diagonal_segment_measures_the_gap_along_it() {
    // Segmento de comprimento 5 na direção (0,6; 0,8).
    let found = layout_on((0.0, 0.0), (3.0, 4.0), &door(1.0));
    assert_axis(found.slices[0], (1.2, 1.6), (1.35, 1.8));
    assert_point(found.slices[0].at(0.0, 1.0).unwrap(), (0.96, 1.78));
}

#[test]
fn jambs_sit_inside_both_ends_of_the_gap() {
    let [start, end] = layout(&door(1.0)).jambs;
    // 0,08 ao longo e 0,24 + 0,1 através.
    let expected = [(2.5, -0.17), (2.58, -0.17), (2.58, 0.17), (2.5, 0.17)];
    for (found, expected) in start.into_iter().zip(expected) {
        assert_point(found, expected);
    }
    let expected = [(3.5, -0.17), (3.42, -0.17), (3.42, 0.17), (3.5, 0.17)];
    for (found, expected) in end.into_iter().zip(expected) {
        assert_point(found, expected);
    }
}

#[test]
fn bounds_cover_the_closed_sprite() {
    let found = layout(&door(1.0)).bounds;
    assert_point(found.min(), (2.5, -HALF));
    assert_point(found.max(), (3.5, HALF));
}

#[test]
fn bounds_cover_the_open_leaf_out_of_the_wall() {
    let mut open = door(1.0);
    open.open = true;
    let found = layout(&open).bounds;
    assert_point(found.min(), (2.5 - HALF, -0.17));
    assert_point(found.max(), (3.5, 1.0));
}

#[test]
fn opening_of_a_segment_the_wall_does_not_have_has_no_layout() {
    let wall = Wall::new(
        WallId::from_uuid(Uuid::from_u128(1)),
        vec![point(0.0, 0.0), point(4.0, 0.0)],
        false,
        WallThickness::DEFAULT,
        Paint::Solid(Color::rgb(0, 0, 0)),
        Vec::new(),
    )
    .unwrap();
    let mut elsewhere = door(1.0);
    elsewhere.segment = 3;
    assert_eq!(opening_layout(&wall, &elsewhere), None);
}
