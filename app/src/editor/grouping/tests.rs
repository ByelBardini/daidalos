use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    AreaFill, Color, DocumentName, GroupId, LayerId, LightId, LightSource, MapDocument,
    ObjectAssetId, ObjectId, ObjectRef, ObjectScale, ObjectSize, Paint, PlacedObject, PointLight,
    Rotation, ShapeId, Wall, WallId, WallThickness,
};
use daidalos_core::geometry::{ShapeGeometry, WorldPoint, WorldRect};
use uuid::Uuid;

use super::*;
use crate::editor::light_selection::LightingPick;
use crate::editor::object_selection::{ObjectGesture, ObjectLayerSelection, ObjectRelease};
use crate::editor::selection_gesture::{LayerSelection, SelectionGesture, SelectionRelease};
use crate::editor::wall_selection::{WallGesture, WallRelease};
use crate::test_support::SequentialIdSource;

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).expect("finite")
}

fn uuid(n: u128) -> Uuid {
    Uuid::from_u128(1000 + n)
}

fn group(n: u128) -> GroupId {
    GroupId::from_uuid(uuid(n))
}

fn oid(n: u128) -> ObjectId {
    ObjectId::from_uuid(uuid(n))
}

fn wid(n: u128) -> WallId {
    WallId::from_uuid(uuid(n))
}

fn sid(n: u128) -> ShapeId {
    ShapeId::from_uuid(uuid(n))
}

/// Barril de 1 célula em `(x, 2)`.
fn barrel(n: u128, x: f32, group: Option<GroupId>) -> PlacedObject {
    PlacedObject {
        id: oid(n),
        asset: ObjectRef::Builtin {
            id: ObjectAssetId::new("barril").expect("valid id"),
        },
        position: point(x, 2.0),
        size: ObjectSize::new(1.0, 1.0).expect("valid size"),
        rotation: Rotation::default(),
        scale: ObjectScale::DEFAULT,
        flip_x: false,
        flip_y: false,
        light: None,
        blocks_light: false,
        tint: None,
        group,
    }
}

/// Parede horizontal de 2 células a partir de `(x, 2)`.
fn wall(n: u128, x: f32, group: Option<GroupId>) -> Wall {
    let points = vec![point(x, 2.0), point(x + 2.0, 2.0)];
    let paint = Paint::Solid(Color::rgb(0, 0, 0));
    Wall::new(wid(n), points, false, WallThickness::DEFAULT, paint, vec![])
        .expect("valid wall")
        .with_group(group)
}

/// Quadrado de 1 célula a partir de `(x, 2)`.
fn square(n: u128, x: f32, group: Option<GroupId>) -> AreaFill {
    let rect = WorldRect::from_corners(point(x, 2.0), point(x + 1.0, 3.0));
    let geometry = ShapeGeometry::rect(rect).expect("a rect with area");
    let fill = Some(Paint::Solid(Color::rgb(9, 9, 9)));
    AreaFill::new(sid(n), geometry, fill, None).with_group(group)
}

fn blank() -> MapEditing {
    let name = DocumentName::new("Cripta").expect("valid name");
    MapEditing::new(MapDocument::new(name))
}

fn run(editing: &mut MapEditing, command: EditCommand) {
    editing.execute(command).expect("accepted command");
}

/// Três barris em x = 2, 5 e 8: os dois primeiros agrupados, o terceiro solto.
fn barrels() -> Vec<PlacedObject> {
    vec![
        barrel(1, 2.0, Some(group(50))),
        barrel(2, 5.0, Some(group(50))),
        barrel(3, 8.0, None),
    ]
}

fn walls() -> Vec<Wall> {
    vec![
        wall(1, 0.0, Some(group(50))),
        wall(2, 4.0, Some(group(50))),
        wall(3, 8.0, None),
    ]
}

fn squares() -> Vec<AreaFill> {
    vec![
        square(1, 0.0, Some(group(50))),
        square(2, 4.0, Some(group(50))),
        square(3, 8.0, None),
    ]
}

fn with_objects(objects: Vec<PlacedObject>, selected: &[u128]) -> MapEditing {
    let mut editing = blank();
    let layer = LayerId::THIRD;
    run(&mut editing, EditCommand::AddObjects { layer, objects });
    editing.set_active_layer(layer);
    editing.select_objects(selected.iter().map(|&n| oid(n)).collect());
    editing
}

fn with_walls(walls: Vec<Wall>, selected: &[u128]) -> MapEditing {
    let mut editing = blank();
    let layer = LayerId::SECOND;
    for wall in walls {
        run(&mut editing, EditCommand::AddWall { layer, wall });
    }
    editing.set_active_layer(layer);
    editing.select_walls(WallSelection {
        walls: selected.iter().map(|&n| wid(n)).collect(),
        openings: vec![],
    });
    editing
}

fn with_squares(shapes: Vec<AreaFill>, selected: &[u128]) -> MapEditing {
    let mut editing = blank();
    for shape in shapes {
        let layer = LayerId::FIRST;
        run(&mut editing, EditCommand::AddShape { layer, shape });
    }
    editing.select(selected.iter().map(|&n| sid(n)).collect());
    editing
}

fn object_press(selected: &[u128], x: f32, shift: bool) -> (ObjectGesture, Option<Vec<ObjectId>>) {
    let objects = barrels();
    let selected: Vec<ObjectId> = selected.iter().map(|&n| oid(n)).collect();
    let layer = ObjectLayerSelection {
        objects: &objects,
        selected: &selected,
    };
    ObjectGesture::press(layer, point(x, 2.0), None, shift)
}

fn wall_press(selected: &[u128], x: f32, shift: bool) -> (WallGesture, Option<WallSelection>) {
    let current = WallSelection {
        walls: selected.iter().map(|&n| wid(n)).collect(),
        openings: vec![],
    };
    WallGesture::press(&walls(), &current, (point(x, 2.0), 0.1), shift)
}

fn picked_walls(numbers: &[u128]) -> WallSelection {
    WallSelection {
        walls: numbers.iter().map(|&n| wid(n)).collect(),
        openings: vec![],
    }
}

fn square_press(
    selected: &[u128],
    x: f32,
    shift: bool,
) -> (SelectionGesture, Option<Vec<ShapeId>>) {
    let shapes = squares();
    let selected: Vec<ShapeId> = selected.iter().map(|&n| sid(n)).collect();
    let layer = LayerSelection {
        shapes: &shapes,
        selected: &selected,
    };
    SelectionGesture::press(layer, point(x, 2.5), None, shift)
}

#[test]
fn click_on_a_member_picks_the_whole_group_of_every_kind() {
    assert_eq!(object_press(&[], 2.0, false).1, Some(vec![oid(1), oid(2)]));
    assert_eq!(wall_press(&[], 1.0, false).1, Some(picked_walls(&[1, 2])));
    assert_eq!(square_press(&[], 0.5, false).1, Some(vec![sid(1), sid(2)]));
}

#[test]
fn shift_click_adds_and_takes_the_whole_group() {
    let added = object_press(&[3], 5.0, true).1;
    assert_eq!(added, Some(vec![oid(3), oid(1), oid(2)]));
    assert_eq!(object_press(&[1, 2, 3], 2.0, true).1, Some(vec![oid(3)]));
    assert_eq!(
        wall_press(&[1, 2, 3], 1.0, true).1,
        Some(picked_walls(&[3]))
    );
    assert_eq!(square_press(&[1, 2, 3], 4.5, true).1, Some(vec![sid(3)]));
}

#[test]
fn box_touching_one_member_picks_the_group() {
    let objects = barrels();
    let layer = ObjectLayerSelection {
        objects: &objects,
        selected: &[],
    };
    let mut gesture = ObjectGesture::press(layer, point(1.0, 0.0), None, false).0;
    gesture.drag(point(2.0, 2.0), false, false);
    let release = gesture.release(LayerId::THIRD, layer);
    assert_eq!(release, Some(ObjectRelease::Select(vec![oid(1), oid(2)])));

    let (mut gesture, _) = wall_press(&[], 3.0, false);
    gesture.drag(point(3.0, 0.0), false).expect("drag");
    gesture.drag(point(4.5, 3.0), false).expect("drag");
    let release = gesture.release(LayerId::SECOND, &walls(), &WallSelection::default());
    assert_eq!(release, Some(WallRelease::Select(picked_walls(&[2, 1]))));

    let shapes = squares();
    let layer = LayerSelection {
        shapes: &shapes,
        selected: &[],
    };
    let mut gesture = SelectionGesture::press(layer, point(3.0, 1.0), None, false).0;
    gesture.drag(point(4.5, 2.5), false, false).expect("drag");
    let release = gesture.release(LayerId::FIRST, layer);
    let both = vec![sid(2), sid(1)];
    assert_eq!(release, Some(SelectionRelease::Select(both)));
}

#[test]
fn dragging_an_isolated_member_moves_only_it() {
    let (mut gesture, selection) = object_press(&[1], 2.0, false);
    assert_eq!(selection, None);
    gesture.drag(point(2.0, 4.0), false, false);
    let objects = barrels();
    let selected = [oid(1)];
    let layer = ObjectLayerSelection {
        objects: &objects,
        selected: &selected,
    };
    let moved = gesture.preview(layer).expect("moved");
    assert_eq!(moved.len(), 1);
    assert_eq!(moved[0].id, oid(1));

    assert_eq!(wall_press(&[1], 1.0, false).1, None);
    assert_eq!(square_press(&[1], 0.5, false).1, None);
}

#[test]
fn double_click_on_a_member_selects_only_it() {
    let mut objects = with_objects(barrels(), &[1, 2]);
    assert!(isolate_at(&mut objects, point(5.0, 2.0), 0.1));
    assert_eq!(objects.object_selection(), [oid(2)]);

    let mut walls = with_walls(walls(), &[1, 2]);
    assert!(isolate_at(&mut walls, point(5.0, 2.0), 0.1));
    assert_eq!(walls.wall_selection(), &picked_walls(&[2]));

    let mut shapes = with_squares(squares(), &[1, 2]);
    assert!(isolate_at(&mut shapes, point(0.5, 2.5), 0.1));
    assert_eq!(shapes.selection(), [sid(1)]);
}

#[test]
fn double_click_leaves_isolated_ungrouped_and_empty_alone() {
    let mut walls = with_walls(walls(), &[2]);
    assert!(!isolate_at(&mut walls, point(5.0, 2.0), 0.1));
    assert!(!isolate_at(&mut walls, point(9.0, 2.0), 0.1));
    assert!(!isolate_at(&mut walls, point(20.0, 9.0), 0.1));
    assert_eq!(walls.wall_selection(), &picked_walls(&[2]));
}

#[test]
fn grouping_loose_items_is_one_undo_step_for_every_kind() {
    let ids = SequentialIdSource::default();
    let cases = [
        with_objects(vec![barrel(1, 2.0, None), barrel(2, 5.0, None)], &[1, 2]),
        with_walls(vec![wall(1, 0.0, None), wall(2, 4.0, None)], &[1, 2]),
        with_squares(vec![square(1, 0.0, None), square(2, 4.0, None)], &[1, 2]),
    ];
    for mut editing in cases {
        let before = editing.document().clone();
        assert_eq!(selected_group(&editing), None);
        let command = group_command(&editing, &ids).expect("two loose items");
        run(&mut editing, command);
        assert!(selected_group(&editing).is_some());
        assert_eq!(group_command(&editing, &ids), None);
        editing.undo().expect("undoes");
        assert_eq!(editing.document(), &before);
    }
}

#[test]
fn grouping_two_groups_makes_one_new_group() {
    let objects = vec![
        barrel(1, 2.0, Some(group(50))),
        barrel(2, 4.0, Some(group(50))),
        barrel(3, 6.0, Some(group(60))),
        barrel(4, 8.0, Some(group(60))),
    ];
    let mut editing = with_objects(objects, &[1, 2, 3, 4]);
    assert_eq!(selected_group(&editing), None);
    let command = group_command(&editing, &SequentialIdSource::default()).expect("merge");
    run(&mut editing, command);
    let groups: Vec<_> = editing
        .active_objects()
        .iter()
        .map(|object| object.group)
        .collect();
    let new = Some(GroupId::from_uuid(Uuid::from_u128(1)));
    assert_eq!(groups, [new; 4]);
}

#[test]
fn ungroup_from_an_isolated_member_frees_every_member() {
    let mut editing = with_walls(walls(), &[1]);
    let command = ungroup_command(&editing).expect("grouped");
    run(&mut editing, command);
    let groups: Vec<_> = editing.active_walls().iter().map(Wall::group).collect();
    assert_eq!(groups, [None; 3]);
    assert_eq!(ungroup_command(&editing), None);
    editing.undo().expect("undoes");
    assert_eq!(editing.active_walls(), walls());
}

#[test]
fn selected_group_is_the_exact_whole_group_only() {
    assert_eq!(
        selected_group(&with_objects(barrels(), &[1, 2])),
        Some(group(50))
    );
    assert_eq!(selected_group(&with_objects(barrels(), &[1])), None);
    assert_eq!(selected_group(&with_objects(barrels(), &[1, 2, 3])), None);
}

#[test]
fn one_item_lights_and_notes_do_not_group() {
    let ids = SequentialIdSource::default();
    let one = with_objects(vec![barrel(1, 2.0, None)], &[1]);
    assert_eq!(group_command(&one, &ids), None);

    let mut lit = blank();
    let layer = LayerId::FOURTH;
    let light = |n| PointLight {
        id: LightId::from_uuid(uuid(n)),
        position: point(1.0, 1.0),
        source: LightSource::DEFAULT,
    };
    let lights = vec![light(1), light(2)];
    run(&mut lit, EditCommand::AddLights { layer, lights });
    lit.set_active_layer(layer);
    lit.select_lighting(LightingPick {
        lights: vec![LightId::from_uuid(uuid(1)), LightId::from_uuid(uuid(2))],
        areas: vec![],
    });
    assert_eq!(group_command(&lit, &ids), None);
    assert_eq!(ungroup_command(&lit), None);
}
