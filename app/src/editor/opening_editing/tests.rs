use daidalos_core::document::{Color, OpeningKind, OpeningSprite, Paint, WallThickness};
use daidalos_core::geometry::PixelsPerCell;
use uuid::Uuid;

use super::*;
use crate::editor::object_placing::Mirror;

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).expect("finite")
}

fn id(n: u128) -> OpeningId {
    OpeningId::from_uuid(Uuid::from_u128(n))
}

/// Porta no segmento de 8 células, com o vão em `(from, from + width)`.
fn door(n: u128, from: f32, width: f32) -> Opening {
    Opening {
        id: id(n),
        kind: OpeningKind::Door,
        segment: 0,
        center: SegmentFraction::new((from + width / 2.0) / 8.0).expect("fraction"),
        width: OpeningWidth::new(width).expect("width"),
        sprite: OpeningSprite::DoorWood,
        open: false,
        flip_x: false,
        flip_y: false,
    }
}

fn wall(n: u128, y: f32, length: f32, openings: Vec<Opening>) -> Wall {
    Wall::new(
        WallId::from_uuid(Uuid::from_u128(n)),
        vec![point(0.0, y), point(length, y)],
        false,
        WallThickness::DEFAULT,
        Paint::Solid(Color::rgb(0, 0, 0)),
        openings,
    )
    .expect("valid wall")
}

/// O vão `(início, fim)` da abertura 1 depois de arrastar de `from` a `to`.
fn dragged(walls: &[Wall], end: Option<OpeningEnd>, from: f32, to: f32) -> Option<(f32, f32)> {
    let mut drag = OpeningDrag::new(walls.to_vec(), id(1), end, point(from, 0.0))?;
    drag.drag(point(to, 0.0), true);
    let changed = drag.release()?;
    let (wall, opening) = find(&changed, id(1))?;
    Some(span(wall.segments().nth(opening.segment)?, opening))
}

fn one_door(openings: Vec<Opening>) -> Vec<Wall> {
    vec![wall(1, 0.0, 8.0, openings)]
}

#[test]
fn dragging_the_high_end_keeps_the_low_one() {
    let walls = one_door(vec![door(1, 2.0, 1.0)]);
    let ends = dragged(&walls, Some(OpeningEnd::High), 3.0, 4.5);
    assert_eq!(ends, Some((2.0, 4.5)));
}

#[test]
fn an_end_stops_at_half_a_cell_four_cells_the_segment_and_the_neighbor() {
    let alone = one_door(vec![door(1, 2.0, 1.0)]);
    let high = Some(OpeningEnd::High);
    assert_eq!(dragged(&alone, high, 3.0, 0.0), Some((2.0, 2.5)));
    assert_eq!(dragged(&alone, high, 3.0, 20.0), Some((2.0, 6.0)));
    let late = one_door(vec![door(1, 6.0, 1.0)]);
    assert_eq!(dragged(&late, high, 7.0, 20.0), Some((6.0, 8.0)));
    let crowded = one_door(vec![door(1, 2.0, 1.0), door(2, 4.0, 1.0)]);
    assert_eq!(dragged(&crowded, high, 3.0, 6.0), Some((2.0, 4.0)));
    let low = Some(OpeningEnd::Low);
    assert_eq!(dragged(&alone, low, 2.0, -5.0), Some((0.0, 3.0)));
}

#[test]
fn the_middle_slides_in_half_cells_and_locks_at_the_segment_ends() {
    let walls = one_door(vec![door(1, 2.0, 1.0)]);
    assert_eq!(dragged(&walls, None, 2.5, 4.1), Some((3.5, 4.5)));
    assert_eq!(dragged(&walls, None, 2.5, 30.0), Some((7.0, 8.0)));
    assert_eq!(dragged(&walls, None, 2.5, 2.55), None);
}

#[test]
fn the_middle_moves_to_another_wall_when_it_fits() {
    let walls = vec![
        wall(1, 0.0, 8.0, vec![door(1, 2.0, 1.0)]),
        wall(2, 3.0, 8.0, Vec::new()),
    ];
    let mut drag = OpeningDrag::new(walls, id(1), None, point(2.5, 0.0)).expect("grabs");
    drag.drag(point(5.0, 2.8), true);
    let changed = drag.release().expect("fits");
    assert_eq!(changed[0].openings().len(), 0);
    assert_eq!(changed[1].openings()[0].id, id(1));
}

#[test]
fn a_wall_too_short_keeps_the_last_place_and_releasing_changes_nothing() {
    let walls = vec![
        wall(1, 0.0, 8.0, vec![door(1, 2.0, 1.0)]),
        wall(2, 3.0, 0.5, Vec::new()),
    ];
    let mut drag = OpeningDrag::new(walls, id(1), None, point(2.5, 0.0)).expect("grabs");
    drag.drag(point(4.0, 0.0), true);
    drag.drag(point(0.2, 3.0), true);
    assert_eq!(drag.preview().len(), 1);
    assert_eq!(drag.release(), None);
}

#[test]
fn an_end_is_caught_within_6_screen_pixels() {
    let walls = one_door(vec![door(1, 2.0, 1.0)]);
    let camera = Camera::new(point(0.0, 0.0), PixelsPerCell::DEFAULT);
    let under = |x: f32| {
        let at = ScreenPoint::new(x, 0.0).expect("finite");
        end_under(&walls[0], &door(1, 2.0, 1.0), camera, at)
    };
    assert_eq!(under(216.0), Some(OpeningEnd::High));
    assert_eq!(under(134.0), Some(OpeningEnd::Low));
    assert_eq!(under(217.0), None);
}

#[test]
fn only_a_single_opening_is_handled_and_its_kind_swaps() {
    let walls = one_door(vec![door(1, 2.0, 1.0)]);
    let mut selected = WallSelection {
        walls: Vec::new(),
        openings: vec![id(1)],
    };
    assert!(handled_opening(&walls, &selected).is_some());
    selected.walls.push(walls[0].id());
    assert_eq!(handled_opening(&walls, &selected), None);
    let window = with_edit(&walls, id(1), OpeningEdit::Kind(OpeningKind::Window)).expect("swaps");
    assert_eq!(window.openings()[0].kind, OpeningKind::Window);
    assert_eq!(
        with_edit(&walls, id(1), OpeningEdit::Kind(OpeningKind::Door)),
        None
    );
}

#[test]
fn switching_the_kind_takes_the_new_default_sprite_and_closes() {
    let decorated = Opening {
        sprite: OpeningSprite::DoorGrate,
        open: true,
        flip_x: true,
        ..door(1, 2.0, 1.0)
    };
    let walls = one_door(vec![decorated]);
    let changed =
        with_edit(&walls, id(1), OpeningEdit::Kind(OpeningKind::Window)).expect("changed");
    let got = &changed.openings()[0];
    assert_eq!((got.sprite, got.open), (OpeningSprite::WindowGlass, false));
    assert!(got.flip_x);
}

#[test]
fn flip_open_and_sprite_change_the_selected_door_but_not_a_window_sprite() {
    let walls = one_door(vec![door(1, 2.0, 1.0)]);
    let flip = OpeningEdit::Flip(Mirror::Vertical);
    let flipped = with_edit(&walls, id(1), flip).expect("flips");
    assert!(flipped.openings()[0].flip_y);
    let open = with_edit(&walls, id(1), OpeningEdit::Open(true)).expect("opens");
    assert!(open.openings()[0].open);
    let grate = OpeningEdit::Sprite(OpeningSprite::DoorGrate);
    let grated = with_edit(&walls, id(1), grate).expect("redraws");
    assert_eq!(grated.openings()[0].sprite, OpeningSprite::DoorGrate);
    let foreign = OpeningEdit::Sprite(OpeningSprite::WindowBars);
    assert_eq!(with_edit(&walls, id(1), foreign), None);
}
