use daidalos_core::document::{
    Color, Opening, OpeningSprite, OpeningWidth, Paint, SegmentFraction, WallThickness,
};

use dioxus::prelude::{Key, Modifiers};

use super::*;
use crate::editor::object_placing::Mirror;

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).expect("finite")
}

fn wall(points: &[(f32, f32)], openings: Vec<Opening>) -> Vec<Wall> {
    let wall = Wall::new(
        WallId::from_uuid(Uuid::from_u128(1)),
        points.iter().map(|&(x, y)| point(x, y)).collect(),
        false,
        WallThickness::DEFAULT,
        Paint::Solid(Color::rgb(0, 0, 0)),
        openings,
    )
    .expect("valid wall");
    vec![wall]
}

fn straight() -> Vec<Wall> {
    wall(&[(0.0, 0.0), (8.0, 0.0)], Vec::new())
}

fn drag(walls: &[Wall], from: (f32, f32), to: (f32, f32)) -> Option<OpeningPlacement> {
    let mut draft = OpeningDraft::default();
    draft.moved(walls, point(from.0, from.1), true);
    draft.press();
    draft.moved(walls, point(to.0, to.1), true);
    draft.release()
}

/// (largura, centro em células desde o início do segmento de 8).
fn measured(placement: Option<OpeningPlacement>) -> (f32, f32) {
    let span = placement.expect("the opening fits").span;
    (span.width.get(), span.center.get() * 8.0)
}

#[test]
fn hovering_near_a_wall_previews_the_half_cell_under_the_cursor() {
    let mut draft = OpeningDraft::default();
    draft.moved(&straight(), point(3.1, 0.15), true);
    let preview = draft.preview().expect("near the wall");
    assert_eq!(
        (preview.start, preview.end),
        (point(3.0, 0.0), point(3.5, 0.0))
    );
}

#[test]
fn dragging_picks_the_width_between_press_and_release() {
    let placed = drag(&straight(), (2.0, 0.0), (4.5, 0.2));
    assert_eq!(measured(placed), (2.5, 3.25));
}

#[test]
fn click_without_dragging_is_half_a_cell() {
    let placed = drag(&straight(), (3.0, 0.0), (3.1, 0.0));
    assert_eq!(measured(placed), (0.5, 3.25));
}

#[test]
fn dragging_backwards_mirrors_the_span() {
    let placed = drag(&straight(), (4.0, 0.0), (2.0, 0.0));
    assert_eq!(measured(placed), (2.5, 3.25));
}

#[test]
fn dragging_grows_from_half_a_cell_in_half_steps() {
    let walls = straight();
    let widths = [3.1, 3.5, 4.0, 4.5].map(|to| measured(drag(&walls, (3.0, 0.0), (to, 0.0))).0);
    assert_eq!(widths, [0.5, 0.5, 1.0, 1.5]);
}

#[test]
fn clicking_the_very_end_keeps_the_half_cell_inside_the_wall() {
    let placed = drag(&straight(), (8.0, 0.0), (8.0, 0.0));
    assert_eq!(measured(placed), (0.5, 7.75));
}

#[test]
fn dragging_past_the_end_stops_at_the_end() {
    let placed = drag(&straight(), (6.0, 0.0), (20.0, 0.0));
    assert_eq!(measured(placed), (2.0, 7.0));
}

#[test]
fn dragging_toward_another_segment_keeps_the_first_one() {
    let corner = wall(&[(0.0, 0.0), (4.0, 0.0), (4.0, 4.0)], Vec::new());
    let placed = drag(&corner, (1.0, 0.0), (4.0, 3.0)).expect("fits");
    assert_eq!(placed.span.segment, 0);
}

#[test]
fn far_from_every_wall_there_is_no_preview() {
    let mut draft = OpeningDraft::default();
    draft.moved(&straight(), point(3.0, 2.0), true);
    assert_eq!(draft, OpeningDraft::Idle);
    assert_eq!(drag(&straight(), (3.0, 2.0), (4.0, 2.0)), None);
}

#[test]
fn colliding_with_another_opening_hides_the_preview_and_places_nothing() {
    let door = Opening {
        id: OpeningId::from_uuid(Uuid::from_u128(9)),
        kind: OpeningKind::Door,
        segment: 0,
        center: SegmentFraction::MIDDLE,
        width: OpeningWidth::DEFAULT,
        sprite: OpeningSprite::DoorWood,
        open: false,
        flip_x: false,
        flip_y: false,
    };
    let walls = wall(&[(0.0, 0.0), (8.0, 0.0)], vec![door]);
    let mut draft = OpeningDraft::default();
    draft.moved(&walls, point(4.0, 0.0), true);
    assert_eq!(draft.preview(), None);
    assert_eq!(drag(&walls, (4.0, 0.0), (4.0, 0.0)), None);
}

#[test]
fn segment_shorter_than_half_a_cell_takes_no_opening() {
    let short = wall(&[(0.0, 0.0), (0.4, 0.0)], Vec::new());
    assert_eq!(drag(&short, (0.2, 0.0), (0.2, 0.0)), None);
}

fn chosen(edits: &[OpeningEdit]) -> OpeningChoice {
    let choice = OpeningChoice::default();
    edits
        .iter()
        .fold(choice, |choice, &edit| choice.edited(edit))
}

#[test]
fn switching_the_kind_back_and_forth_remembers_each_sprite() {
    let window = chosen(&[
        OpeningEdit::Sprite(OpeningSprite::DoorGrate),
        OpeningEdit::Open(true),
        OpeningEdit::Sprite(OpeningSprite::WindowBars),
    ]);
    assert_eq!(window.kind(), OpeningKind::Window);
    assert_eq!(window.sprite(), OpeningSprite::WindowBars);
    assert!(!window.is_open());
    let door = window.edited(OpeningEdit::Kind(OpeningKind::Door));
    assert_eq!(door.sprite(), OpeningSprite::DoorGrate);
    assert!(door.is_open());
    let again = door.edited(OpeningEdit::Kind(OpeningKind::Window));
    assert_eq!(again.sprite(), OpeningSprite::WindowBars);
}

#[test]
fn the_placed_opening_carries_the_whole_choice() {
    let walls = wall(&[(0.0, 0.0), (8.0, 0.0)], Vec::new());
    let mut draft = OpeningDraft::default();
    draft.moved(&walls, point(4.0, 0.0), true);
    let span = draft.placement().expect("fits").span;
    let choice = chosen(&[
        OpeningEdit::Sprite(OpeningSprite::DoorDouble),
        OpeningEdit::Open(true),
        OpeningEdit::Flip(Mirror::Horizontal),
        OpeningEdit::Flip(Mirror::Vertical),
    ]);
    let placed = choice.opening(OpeningId::from_uuid(Uuid::nil()), span);
    assert_eq!(placed.sprite, OpeningSprite::DoorDouble);
    assert!(placed.open && placed.flip_x && placed.flip_y);
    assert_eq!(OpeningChoice::of(&placed).sprite(), placed.sprite);
}

#[test]
fn only_plain_x_and_y_mirror_the_opening() {
    let key = |text: &str| Key::Character(text.to_owned());
    let none = Modifiers::empty();
    let flip = |axis| Some(OpeningEdit::Flip(axis));
    assert_eq!(
        OpeningEdit::from_key(&key("X"), none),
        flip(Mirror::Horizontal)
    );
    assert_eq!(
        OpeningEdit::from_key(&key("y"), none),
        flip(Mirror::Vertical)
    );
    assert_eq!(OpeningEdit::from_key(&key("x"), Modifiers::CONTROL), None);
    assert_eq!(OpeningEdit::from_key(&key("z"), none), None);
}
