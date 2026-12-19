use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    GroupId, LayerId, ObjectAssetId, ObjectId, ObjectRef, ObjectScale, ObjectSize, PlacedObject,
    Rotation,
};
use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
use dioxus::prelude::{Key, Modifiers};
use uuid::Uuid;

use super::*;
use crate::editor::object_placing::Mirror;
use crate::test_support::SequentialIdSource;

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).expect("finite")
}

fn id(n: u128) -> ObjectId {
    ObjectId::from_uuid(Uuid::from_u128(1000 + n))
}

fn object(n: u128, at: (f32, f32), size: (f32, f32)) -> PlacedObject {
    PlacedObject {
        id: id(n),
        asset: ObjectRef::Builtin {
            id: ObjectAssetId::new("barril").expect("valid id"),
        },
        position: point(at.0, at.1),
        size: ObjectSize::new(size.0, size.1).expect("valid size"),
        rotation: Rotation::default(),
        scale: ObjectScale::DEFAULT,
        flip_x: false,
        flip_y: false,
        light: None,
        blocks_light: false,
        tint: None,
        group: None,
    }
}

/// Dois barris de 1 célula em (2, 2) e (6, 2).
fn pair() -> Vec<PlacedObject> {
    vec![
        object(1, (2.0, 2.0), (1.0, 1.0)),
        object(2, (6.0, 2.0), (1.0, 1.0)),
    ]
}

fn near(got: WorldPoint, x: f32, y: f32) {
    let off = (got.x() - x).abs().max((got.y() - y).abs());
    assert!(off < 1e-3, "got {got:?}, expected ({x}, {y})");
}

fn press(
    layer: ObjectLayerSelection<'_>,
    at: (f32, f32),
    shift: bool,
) -> (ObjectGesture, Option<Vec<ObjectId>>) {
    ObjectGesture::press(layer, point(at.0, at.1), None, shift)
}

fn of<'a>(objects: &'a [PlacedObject], selected: &'a [ObjectId]) -> ObjectLayerSelection<'a> {
    ObjectLayerSelection { objects, selected }
}

/// Um arraste sobre `handle`, com o snap e o Alt (`free`) do momento.
#[derive(Clone, Copy)]
struct Drag {
    from: (f32, f32),
    to: (f32, f32),
    handle: Option<ObjectHandle>,
    free: bool,
    snap: bool,
}

fn drag(from: (f32, f32), to: (f32, f32), handle: Option<ObjectHandle>) -> Drag {
    Drag {
        from,
        to,
        handle,
        free: false,
        snap: true,
    }
}

/// Aperta, arrasta e solta; devolve os objetos trocados.
fn gesture(layer: ObjectLayerSelection<'_>, drag: Drag) -> Vec<PlacedObject> {
    let from = point(drag.from.0, drag.from.1);
    let (mut gesture, _) = ObjectGesture::press(layer, from, drag.handle, false);
    gesture.drag(point(drag.to.0, drag.to.1), drag.snap, drag.free);
    match gesture.release(LayerId::THIRD, layer) {
        Some(ObjectRelease::Command(EditCommand::ReplaceObjects { objects, .. })) => objects,
        None => Vec::new(),
        other => unreachable!("unexpected {other:?}"),
    }
}

#[test]
fn the_top_object_under_the_point_respects_the_rotation() {
    let mut bar = object(2, (2.0, 2.0), (4.0, 0.2));
    bar.rotation = Rotation::new(90.0).expect("finite");
    let objects = vec![object(1, (2.0, 2.0), (1.0, 1.0)), bar];

    let (_, top) = press(of(&objects, &[]), (2.0, 2.0), false);
    assert_eq!(top, Some(vec![id(2)]));
    let (_, standing) = press(of(&objects, &[]), (2.0, 3.8), false);
    assert_eq!(standing, Some(vec![id(2)]));
    let (_, aside) = press(of(&objects, &[]), (3.8, 2.0), false);
    assert_eq!(aside, Some(Vec::new()));
}

#[test]
fn shift_adds_and_removes_and_pressing_a_selected_one_keeps_the_group() {
    let objects = pair();
    let (_, added) = press(of(&objects, &[id(1)]), (6.0, 2.0), true);
    assert_eq!(added, Some(vec![id(1), id(2)]));
    let (_, taken) = press(of(&objects, &[id(1), id(2)]), (6.0, 2.0), true);
    assert_eq!(taken, Some(vec![id(1)]));
    let (_, kept) = press(of(&objects, &[id(1), id(2)]), (6.0, 2.0), false);
    assert_eq!(kept, None);
}

#[test]
fn a_marquee_selects_what_it_touches() {
    let objects = pair();
    let (mut drag, cleared) = press(of(&objects, &[id(2)]), (0.0, 0.0), false);
    assert_eq!(cleared, Some(Vec::new()));
    drag.drag(point(2.0, 2.0), true, false);
    assert!(drag.marquee().is_some());
    let layer = ObjectLayerSelection {
        objects: &objects,
        selected: &[],
    };
    assert_eq!(
        drag.release(LayerId::THIRD, layer),
        Some(ObjectRelease::Select(vec![id(1)]))
    );
}

#[test]
fn moving_snaps_the_center_to_half_a_cell_or_not() {
    let objects = pair();
    let both = [id(1), id(2)];
    let moving = drag((2.0, 2.0), (3.3, 2.2), None);
    let snapped = gesture(of(&objects, &both), moving);
    near(snapped[0].position, 3.5, 2.0);
    near(snapped[1].position, 7.5, 2.0);
    let loose = Drag {
        snap: false,
        ..moving
    };
    near(gesture(of(&objects, &both), loose)[0].position, 3.3, 2.2);
}

#[test]
fn releasing_without_a_change_creates_no_step() {
    let objects = pair();
    let one = [id(1)];
    let still = drag((2.0, 2.0), (2.1, 2.1), None);
    assert_eq!(gesture(of(&objects, &one), still), Vec::new());
    let slight = drag((2.0, 1.0), (2.05, 1.0), Some(ObjectHandle::Rotate));
    assert_eq!(gesture(of(&objects, &one), slight), Vec::new());
}

#[test]
fn the_round_handle_turns_in_steps_of_15_degrees_unless_free() {
    let objects = pair();
    let one = [id(1)];
    // De cima do centro até um ponto a 40° no sentido horário.
    let turn = drag(
        (2.0, 1.0),
        (2.642_788, 1.233_956),
        Some(ObjectHandle::Rotate),
    );
    let stepped = gesture(of(&objects, &one), turn);
    assert_eq!(stepped[0].rotation.degrees(), 45.0);
    near(stepped[0].position, 2.0, 2.0);
    let free = gesture(of(&objects, &one), Drag { free: true, ..turn });
    assert!((free[0].rotation.degrees() - 40.0).abs() < 0.01);
}

#[test]
fn several_turn_around_the_center_of_the_group() {
    let objects = pair();
    let quarter = drag((4.0, 0.0), (6.0, 2.0), Some(ObjectHandle::Rotate));
    let turned = gesture(of(&objects, &[id(1), id(2)]), quarter);
    near(turned[0].position, 4.0, 0.0);
    near(turned[1].position, 4.0, 4.0);
    assert_eq!(turned[1].rotation.degrees(), 90.0);
}

#[test]
fn a_corner_scales_evenly_from_the_center() {
    let objects = pair();
    let corner = Some(ObjectHandle::Corner);
    let one = gesture(of(&objects, &[id(1)]), drag((2.5, 2.5), (3.0, 3.0), corner));
    assert!((one[0].scale.get() - 2.0).abs() < 1e-4);
    near(one[0].position, 2.0, 2.0);

    // O conjunto vai de 1,5 a 6,5 por 1,5 a 2,5: o centro é (4, 2).
    let grow = drag((6.5, 2.5), (9.0, 3.0), corner);
    let both = gesture(of(&objects, &[id(1), id(2)]), grow);
    near(both[0].position, 0.0, 2.0);
    near(both[1].position, 8.0, 2.0);
    assert!((both[0].scale.get() - 2.0).abs() < 1e-4);
}

#[test]
fn the_scale_stops_at_the_limits_for_the_whole_group() {
    let mut objects = pair();
    objects[1].scale = ObjectScale::new(5.0).expect("in range");
    let corner = Some(ObjectHandle::Corner);
    let far = drag((6.0, 6.0), (90.0, 90.0), corner);
    let huge = gesture(of(&objects, &[id(1), id(2)]), far);
    assert_eq!((huge[0].scale.get(), huge[1].scale.get()), (2.0, 10.0));
    let inward = drag((2.5, 2.5), (2.0, 2.0), corner);
    let tiny = gesture(of(&objects, &[id(1)]), inward);
    assert_eq!(tiny[0].scale.get(), 0.1);
}

fn act(action: ObjectAction, selected: &[ObjectId]) -> Option<ObjectEdit> {
    let objects = pair();
    let layer = ObjectLayerSelection {
        objects: &objects,
        selected,
    };
    action.edit(LayerId::THIRD, layer, Some(&SequentialIdSource::default()))
}

#[test]
fn mirroring_flips_each_one_in_place() {
    let edit = act(ObjectAction::Mirror(Mirror::Horizontal), &[id(1), id(2)]).expect("edit");
    let EditCommand::ReplaceObjects { objects, .. } = edit.command else {
        unreachable!("{:?}", edit.command);
    };
    assert!(objects.iter().all(|object| object.flip_x && !object.flip_y));
    near(objects[1].position, 6.0, 2.0);
}

#[test]
fn duplicating_offsets_half_a_cell_and_selects_the_copies() {
    let edit = act(ObjectAction::Duplicate, &[id(2)]).expect("edit");
    let EditCommand::AddObjects { objects, .. } = edit.command else {
        unreachable!("{:?}", edit.command);
    };
    near(objects[0].position, 6.5, 2.5);
    assert_ne!(objects[0].id, id(2));
    assert_eq!(edit.select, Some(vec![objects[0].id]));
}

/// As cópias que o Ctrl+D acrescentaria.
fn copies_of(objects: &[PlacedObject], selected: &[ObjectId]) -> Vec<PlacedObject> {
    let ids = SequentialIdSource::default();
    let edit = ObjectAction::Duplicate.edit(LayerId::FIRST, of(objects, selected), Some(&ids));
    match edit.map(|edit| edit.command) {
        Some(EditCommand::AddObjects { objects, .. }) => objects,
        _ => Vec::new(),
    }
}

fn grouped_pair() -> Vec<PlacedObject> {
    let mut objects = pair();
    for object in &mut objects {
        object.group = Some(GroupId::from_uuid(Uuid::from_u128(7_000)));
    }
    objects
}

#[test]
fn duplicating_a_group_makes_a_new_group_that_leaves_the_original_alone() {
    let objects = grouped_pair();
    let copies = copies_of(&objects, &[id(1), id(2)]);
    let new = copies[0].group;
    assert!(new.is_some() && new != objects[0].group, "{new:?}");
    assert_eq!(copies[1].group, new);
}

#[test]
fn duplicating_one_member_leaves_the_copy_without_group() {
    let copies = copies_of(&grouped_pair(), &[id(2)]);
    assert_eq!(copies.len(), 1);
    assert_eq!(copies[0].group, None);
}

#[test]
fn deleting_removes_the_selected_and_nothing_selected_edits_nothing() {
    let edit = act(ObjectAction::Delete, &[id(1)]).expect("edit");
    assert_eq!(
        edit.command,
        EditCommand::RemoveObjects {
            layer: LayerId::THIRD,
            ids: vec![id(1)]
        }
    );
    assert_eq!(act(ObjectAction::Delete, &[]), None);
}

#[test]
fn bringing_to_front_and_sending_to_back_reorder_the_layer() {
    let moved = |action, chosen| match act(action, &[id(chosen)]).expect("edit").command {
        EditCommand::ArrangeObjects { order, .. } => order,
        other => unreachable!("{other:?}"),
    };
    assert_eq!(moved(ObjectAction::BringToFront, 1), [(1, id(1))]);
    assert_eq!(moved(ObjectAction::SendToBack, 2), [(0, id(2))]);
    assert_eq!(act(ObjectAction::BringToFront, &[id(2)]), None);
    assert_eq!(act(ObjectAction::SendToBack, &[id(1)]), None);
}

#[test]
fn brackets_are_the_order_shortcuts() {
    let none = Modifiers::empty();
    let from = |text: &str| ObjectAction::from_key(&Key::Character(text.to_owned()), none);
    assert_eq!(from("]"), Some(ObjectAction::BringToFront));
    assert_eq!(from("["), Some(ObjectAction::SendToBack));
}

#[test]
fn x_y_and_ctrl_d_are_the_selection_shortcuts() {
    let key = |text: &str| Key::Character(text.to_owned());
    let none = Modifiers::empty();
    assert_eq!(
        ObjectAction::from_key(&key("x"), none),
        Some(ObjectAction::Mirror(Mirror::Horizontal))
    );
    assert_eq!(
        ObjectAction::from_key(&key("Y"), Modifiers::SHIFT),
        Some(ObjectAction::Mirror(Mirror::Vertical))
    );
    assert_eq!(
        ObjectAction::from_key(&key("d"), Modifiers::CONTROL),
        Some(ObjectAction::Duplicate)
    );
    assert_eq!(ObjectAction::from_key(&key("d"), none), None);
    assert_eq!(ObjectAction::from_key(&key("x"), Modifiers::CONTROL), None);
}

#[test]
fn handles_are_found_at_the_corners_and_above_the_top() {
    let camera = Camera::new(point(0.0, 0.0), PixelsPerCell::DEFAULT);
    let objects = pair();
    let layer = ObjectLayerSelection {
        objects: &objects,
        selected: &[id(1)],
    };
    let at = |x, y| ScreenPoint::new(x, y).expect("finite");
    assert_eq!(
        layer.handle_under(camera, at(107.0, 107.0)),
        Some(ObjectHandle::Corner)
    );
    assert_eq!(
        layer.handle_under(camera, at(140.0, 72.0)),
        Some(ObjectHandle::Rotate)
    );
    assert_eq!(layer.handle_under(camera, at(140.0, 140.0)), None);
}

#[test]
fn one_turned_object_carries_its_handles_with_it() {
    let camera = Camera::new(point(0.0, 0.0), PixelsPerCell::DEFAULT);
    let at = |x, y| ScreenPoint::new(x, y).expect("finite");
    let mut bar = object(1, (2.0, 2.0), (2.0, 1.0));
    bar.rotation = Rotation::new(90.0).expect("finite");
    let objects = [bar.clone()];
    let one = [id(1)];
    let layer = of(&objects, &one);
    // De pé, o "topo" do objeto aponta para a direita.
    assert_eq!(
        layer.handle_under(camera, at(208.0, 140.0)),
        Some(ObjectHandle::Rotate)
    );
    assert_eq!(layer.handle_under(camera, at(140.0, 37.0)), None);

    bar.size = ObjectSize::new(1.0, 1.0).expect("valid size");
    bar.rotation = Rotation::new(45.0).expect("finite");
    let diamond = [bar];
    let layer = of(&diamond, &one);
    assert_eq!(
        layer.handle_under(camera, at(140.0, 90.5)),
        Some(ObjectHandle::Corner)
    );
    assert_eq!(layer.handle_under(camera, at(90.5, 90.5)), None);
}
