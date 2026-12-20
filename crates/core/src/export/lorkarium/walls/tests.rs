use uuid::Uuid;

use super::*;
use crate::document::{
    Color, DocumentName, ExportArea, OpeningId, OpeningSprite, OpeningWidth, Paint,
    SegmentFraction, WallId, WallThickness,
};
use crate::geometry::CellCoord;

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).unwrap()
}

fn opening(kind: OpeningKind, center: f32, open: bool) -> Opening {
    Opening {
        id: OpeningId::from_uuid(Uuid::from_u128(9)),
        kind,
        segment: 0,
        center: SegmentFraction::new(center).unwrap(),
        width: OpeningWidth::DEFAULT,
        sprite: OpeningSprite::default_for(kind),
        open,
        flip_x: false,
        flip_y: false,
    }
}

fn wall(points: &[(f32, f32)], closed: bool, openings: Vec<Opening>) -> Wall {
    let points = points.iter().map(|&(x, y)| point(x, y)).collect();
    let paint = Paint::Solid(Color::rgb(0, 0, 0));
    let id = WallId::from_uuid(Uuid::from_u128(1));
    Wall::new(id, points, closed, WallThickness::DEFAULT, paint, openings).unwrap()
}

fn frame(x: i32, y: i32, columns: u32, rows: u32) -> Frame {
    Frame::of(ExportArea::new(CellCoord::new(x, y), columns, rows).unwrap())
}

fn items(wall: &Wall) -> Vec<WallItem> {
    items_of(wall, frame(0, 0, 20, 20))
}

#[expect(clippy::too_many_arguments, reason = "os campos do item do contrato")]
fn item(
    kind: ItemKind,
    shape: ItemShape,
    corner: (f64, f64),
    size: (f64, f64),
    points: &[CellPoint],
    door_state: Option<DoorState>,
) -> WallItem {
    WallItem {
        kind,
        shape,
        x: corner.0,
        y: corner.1,
        width: size.0,
        height: size.1,
        points: points.to_vec(),
        door_state,
    }
}

fn line(kind: ItemKind, from: (f64, f64), to_x: f64, state: Option<DoorState>) -> WallItem {
    let size = (to_x - from.0, 0.0);
    let points = [[0.0, 0.0], [size.0, 0.0]];
    item(kind, ItemShape::Line, from, size, &points, state)
}

#[test]
fn straight_wall_is_a_line_with_box_and_relative_points() {
    let built = items(&wall(&[(5.0, 4.0), (2.0, 6.0)], false, Vec::new()));
    let expected = item(
        ItemKind::Wall,
        ItemShape::Line,
        (2.0, 4.0),
        (3.0, 2.0),
        &[[3.0, 0.0], [0.0, 2.0]],
        None,
    );
    assert_eq!(built, vec![expected]);
}

#[test]
fn three_point_wall_is_freehand() {
    let built = items(&wall(
        &[(1.0, 1.0), (4.0, 1.0), (4.0, 3.0)],
        false,
        Vec::new(),
    ));
    assert_eq!(built.len(), 1);
    assert_eq!(built[0].shape, ItemShape::Freehand);
    assert_eq!(built[0].points, vec![[0.0, 0.0], [3.0, 0.0], [3.0, 2.0]]);
}

#[test]
fn closed_wall_without_openings_repeats_the_first_point() {
    let built = items(&wall(
        &[(0.0, 0.0), (4.0, 0.0), (4.0, 4.0)],
        true,
        Vec::new(),
    ));
    assert_eq!(built[0].points.first(), built[0].points.last());
    assert_eq!(built[0].points.len(), 4);
}

#[test]
fn closed_door_splits_the_wall_and_becomes_a_door_line() {
    let door = opening(OpeningKind::Door, 0.5, false);
    let built = items(&wall(&[(1.0, 2.0), (7.0, 2.0)], false, vec![door]));
    assert_eq!(
        built,
        vec![
            line(ItemKind::Wall, (1.0, 2.0), 3.5, None),
            line(ItemKind::Wall, (4.5, 2.0), 7.0, None),
            line(ItemKind::Door, (3.5, 2.0), 4.5, Some(DoorState::Closed)),
        ]
    );
}

#[test]
fn open_door_says_open() {
    let door = opening(OpeningKind::Door, 0.5, true);
    let built = items(&wall(&[(1.0, 2.0), (7.0, 2.0)], false, vec![door]));
    assert_eq!(built[2].door_state, Some(DoorState::Open));
}

#[test]
fn window_is_a_grate_without_door_state() {
    let window = opening(OpeningKind::Window, 0.5, false);
    let built = items(&wall(&[(1.0, 2.0), (7.0, 2.0)], false, vec![window]));
    assert_eq!(built[2], line(ItemKind::Grate, (3.5, 2.0), 4.5, None));
}

#[test]
fn wall_that_leaves_the_area_is_cut_at_the_edge() {
    let built = items_of(
        &wall(&[(2.0, 1.0), (30.0, 1.0)], false, Vec::new()),
        frame(0, 0, 10, 10),
    );
    assert_eq!(built, vec![line(ItemKind::Wall, (2.0, 1.0), 10.0, None)]);
}

#[test]
fn wall_wholly_outside_is_gone() {
    let outside = wall(&[(30.0, 1.0), (40.0, 1.0)], false, Vec::new());
    assert_eq!(items(&outside), Vec::new());
}

#[test]
fn door_cut_by_the_edge_stays_a_line() {
    let door = opening(OpeningKind::Door, 0.5, false);
    let built = items_of(
        &wall(&[(7.0, 1.0), (13.0, 1.0)], false, vec![door]),
        frame(0, 0, 10, 10),
    );
    assert_eq!(
        built,
        vec![
            line(ItemKind::Wall, (7.0, 1.0), 9.5, None),
            line(ItemKind::Door, (9.5, 1.0), 10.0, Some(DoorState::Closed)),
        ]
    );
}

#[test]
fn piece_shorter_than_a_hundredth_is_gone() {
    let built = items_of(
        &wall(&[(9.995, 1.0), (14.0, 1.0)], false, Vec::new()),
        frame(0, 0, 10, 10),
    );
    assert_eq!(built, Vec::new());
}

#[test]
fn more_than_500_points_become_two_joined_items() {
    let points: Vec<(f32, f32)> = (0..600_u16)
        .map(|n| (f32::from(n) * 0.02, f32::from(n % 2)))
        .collect();
    let built = items(&wall(&points, false, Vec::new()));
    let sizes: Vec<usize> = built.iter().map(|item| item.points.len()).collect();
    assert_eq!(sizes, [500, 101]);
    let end =
        |item: &WallItem, at: usize| [item.x + item.points[at][0], item.y + item.points[at][1]];
    assert_eq!(end(&built[0], 499), end(&built[1], 0));
}

#[test]
fn coordinates_keep_two_decimals() {
    let built = items(&wall(&[(1.2345, 2.0), (3.4567, 2.0)], false, Vec::new()));
    assert_eq!((built[0].x, built[0].width), (1.23, 2.23));
}

#[test]
fn negative_area_origin_shifts_the_coordinates() {
    let built = items_of(
        &wall(&[(-3.0, -1.0), (-1.0, -1.0)], false, Vec::new()),
        frame(-4, -2, 10, 10),
    );
    assert_eq!(built, vec![line(ItemKind::Wall, (1.0, 1.0), 3.0, None)]);
}

#[test]
fn layer_that_was_not_chosen_stays_out() {
    let mut map = MapDocument::new(DocumentName::new("Cripta").unwrap());
    let layer = map.layer_mut(LayerId::SECOND).unwrap();
    let straight = wall(&[(1.0, 1.0), (4.0, 1.0)], false, Vec::new());
    layer.walls_mut().unwrap().push(straight);
    let area = frame(0, 0, 10, 10);
    assert_eq!(wall_items(&map, &[LayerId::FIRST], area), Vec::new());
    assert_eq!(wall_items(&map, &[LayerId::SECOND], area).len(), 1);
}
