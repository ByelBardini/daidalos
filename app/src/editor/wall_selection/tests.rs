use daidalos_core::document::{
    Color, DocumentName, Layer, LayerName, MapDocument, OpeningKind, OpeningSprite, OpeningWidth,
    Paint, SegmentFraction, WallThickness,
};
use uuid::Uuid;

use super::*;

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).expect("finite")
}

fn wall_id(n: u128) -> WallId {
    WallId::from_uuid(Uuid::from_u128(n))
}

fn opening(n: u128, along: f32) -> Opening {
    Opening {
        id: OpeningId::from_uuid(Uuid::from_u128(n)),
        kind: OpeningKind::Door,
        segment: 0,
        center: SegmentFraction::new(along / 8.0).expect("fraction"),
        width: OpeningWidth::DEFAULT,
        sprite: OpeningSprite::DoorWood,
        open: false,
        flip_x: false,
        flip_y: false,
    }
}

/// Parede horizontal de 8 células em `y`.
fn wall(n: u128, y: f32, openings: Vec<Opening>) -> Wall {
    Wall::new(
        wall_id(n),
        vec![point(0.0, y), point(8.0, y)],
        false,
        WallThickness::DEFAULT,
        Paint::Solid(Color::rgb(0, 0, 0)),
        openings,
    )
    .expect("valid wall")
}

fn two_walls() -> Vec<Wall> {
    let doors = vec![opening(11, 2.0), opening(12, 6.0)];
    vec![wall(1, 0.0, doors), wall(2, 4.0, Vec::new())]
}

fn selected(walls: &[u128]) -> WallSelection {
    WallSelection {
        walls: walls.iter().map(|&n| wall_id(n)).collect(),
        openings: Vec::new(),
    }
}

const MARGIN: f32 = 6.0 / 70.0;

fn press(
    selection: &WallSelection,
    at: (f32, f32),
    shift: bool,
) -> (WallGesture, Option<WallSelection>) {
    let at = (point(at.0, at.1), MARGIN);
    WallGesture::press(&two_walls(), selection, at, shift)
}

fn document() -> (MapDocument, LayerId) {
    let mut map = MapDocument::new(DocumentName::new("Cripta").expect("name"));
    let layer = LayerId::from_uuid(Uuid::from_u128(99));
    let walls_layer = Layer::walls_layer(layer, LayerName::new("Paredes").expect("name"));
    let add = EditCommand::AddLayer {
        layer: walls_layer,
        index: 1,
    };
    add.apply(&mut map).expect("adds the layer");
    for wall in two_walls() {
        EditCommand::AddWall { layer, wall }
            .apply(&mut map)
            .expect("adds the wall");
    }
    (map, layer)
}

fn walls_of(map: &MapDocument, layer: LayerId) -> Vec<Wall> {
    map.layer(layer).expect("walls layer").walls().to_vec()
}

#[test]
fn click_on_the_body_within_the_reach_picks_the_wall() {
    let near = pick_at(&two_walls(), point(4.0, 0.18), MARGIN);
    assert_eq!(near, Some(WallPick::Wall(wall_id(1))));
    assert_eq!(pick_at(&two_walls(), point(4.0, 0.2), MARGIN), None);
}

#[test]
fn opening_wins_over_the_wall_under_it() {
    let pick = pick_at(&two_walls(), point(2.2, 0.0), MARGIN);
    assert_eq!(pick, Some(WallPick::Opening(opening(11, 2.0).id)));
}

#[test]
fn shift_adds_and_takes_and_empty_click_clears() {
    let (_, both) = press(&selected(&[1]), (4.0, 4.0), true);
    assert_eq!(both, Some(selected(&[1, 2])));
    let (_, one) = press(&selected(&[1, 2]), (4.0, 4.0), true);
    assert_eq!(one, Some(selected(&[1])));
    let (_, cleared) = press(&selected(&[1]), (4.0, 2.0), false);
    assert_eq!(cleared, Some(WallSelection::default()));
}

#[test]
fn box_picks_the_walls_it_touches() {
    let (mut gesture, _) = press(&WallSelection::default(), (-1.0, 3.0), false);
    gesture.drag(point(1.0, 5.0), true).expect("drag");
    let release = gesture.release(LayerId::FIRST, &two_walls(), &WallSelection::default());
    assert_eq!(release, Some(WallRelease::Select(selected(&[2]))));
}

#[test]
fn moving_two_walls_snaps_the_delta_and_openings_follow_with_one_undo() {
    let (mut map, layer) = document();
    let chosen = selected(&[1, 2]);
    let mut gesture = WallGesture::Moving {
        start: point(3.0, 3.0),
        delta: (0.0, 0.0),
    };
    gesture.drag(point(4.3, 3.2), true).expect("drag");
    let release = gesture.release(layer, &walls_of(&map, layer), &chosen);
    let command = match release {
        Some(WallRelease::Command(command)) => Some(command),
        _ => None,
    };
    let undo = command.expect("a move").apply(&mut map).expect("applies");
    let moved = walls_of(&map, layer);
    assert_eq!(moved[0].points()[0], point(1.5, 0.0));
    assert_eq!(moved[0].openings(), two_walls()[0].openings());
    undo.apply(&mut map).expect("undoes");
    assert_eq!(walls_of(&map, layer), two_walls());
}

#[test]
fn delete_removes_walls_and_openings_in_one_step() {
    let (mut map, layer) = document();
    let chosen = WallSelection {
        walls: vec![wall_id(2)],
        openings: vec![opening(11, 2.0).id],
    };
    let command = remove_wall_selection(layer, &two_walls(), &chosen).expect("something");
    let undo = command.apply(&mut map).expect("applies");
    let left = walls_of(&map, layer);
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].openings(), &two_walls()[0].openings()[1..]);
    undo.apply(&mut map).expect("undoes");
    assert_eq!(walls_of(&map, layer), two_walls());
}

#[test]
fn nothing_selected_removes_nothing() {
    let none = WallSelection::default();
    assert_eq!(
        remove_wall_selection(LayerId::FIRST, &two_walls(), &none),
        None
    );
}

#[test]
fn different_styles_read_mixed_and_one_edit_keeps_the_other_part() {
    let mut walls = two_walls();
    let thick = WallThickness::new(0.5).expect("preset");
    walls[1] = walls[1]
        .with_style(thick, Paint::Solid(Color::rgb(9, 9, 9)))
        .expect("restyles");
    let shown = SelectedWalls::of(&walls, &selected(&[1, 2])).expect("two walls");
    assert!(shown.mixed_thickness && shown.mixed_paint);
    let edit = WallStyleEdit::Thickness(thick);
    let restyled = match shown.restyle(LayerId::FIRST, &edit) {
        Some(EditCommand::ReplaceWalls { walls, .. }) => walls,
        _ => Vec::new(),
    };
    assert!(restyled.iter().all(|wall| wall.thickness() == thick));
    assert_eq!(restyled[0].paint(), walls[0].paint());
    assert_eq!(restyled[1].paint(), walls[1].paint());
}

#[test]
fn bounds_of_an_opening_cover_only_its_span() {
    let chosen = WallSelection {
        walls: Vec::new(),
        openings: vec![opening(11, 2.0).id],
    };
    let bounds = selection_bounds(&two_walls(), &chosen).expect("one opening");
    assert!((bounds.width() - 1.2).abs() < 0.01, "{bounds:?}");
    assert!((bounds.height() - 0.2).abs() < 0.01, "{bounds:?}");
    assert_eq!(
        selection_bounds(&two_walls(), &WallSelection::default()),
        None
    );
}

#[test]
fn selection_forgets_what_left_the_layer() {
    let mut chosen = selected(&[1, 7]);
    chosen.openings = vec![opening(11, 2.0).id, opening(70, 1.0).id];
    chosen.retain_in(&two_walls());
    assert_eq!(chosen.walls, vec![wall_id(1)]);
    assert_eq!(chosen.openings, vec![opening(11, 2.0).id]);
}
