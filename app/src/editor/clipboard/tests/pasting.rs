//! Colar: ponto, camada, ids, grupos e recusas.

use super::*;

fn refusal(clipboard: &Clipboard, editing: &MapEditing, placement: Placement) -> PasteRefusal {
    let ids = SequentialIdSource::default();
    paste(clipboard, editing, placement, &ids).expect_err("refused")
}

#[test]
fn two_objects_land_centered_on_the_point_selected_and_with_new_ids() {
    let source = with_objects(vec![object(1, (1.0, 1.0)), object(2, (3.0, 1.0))]);
    let mut target = blank();
    pasted(&copied(&source), &mut target, centered(10.0, 10.0));
    let objects = target.active_objects().to_vec();
    assert_eq!(positions(&objects), [(9.0, 10.0), (11.0, 10.0)]);
    let ids: Vec<ObjectId> = objects.iter().map(|object| object.id).collect();
    assert_eq!(target.object_selection(), ids);
    assert!(!ids.contains(&object(1, (0.0, 0.0)).id));
    assert_eq!(target.active_layer(), Some(LayerId::THIRD));
}

#[test]
fn snap_rounds_the_displacement_and_not_each_item() {
    let source = with_objects(vec![object(1, (1.1, 1.0))]);
    let mut target = blank();
    pasted(&copied(&source), &mut target, centered(5.3, 5.3));
    // deslocamento (4.2, 4.3) -> (4.0, 4.5)
    assert_eq!(positions(target.active_objects()), [(5.1, 5.5)]);
}

#[test]
fn without_snap_the_center_lands_exactly_on_the_point() {
    let source = with_objects(vec![object(1, (1.0, 1.0))]);
    let mut target = blank();
    let free = Placement::Centered {
        at: point(5.25, 7.75),
        snap: false,
    };
    pasted(&copied(&source), &mut target, free);
    assert_eq!(positions(target.active_objects()), [(5.25, 7.75)]);
}

#[test]
fn an_object_keeps_everything_but_id_position_and_group() {
    let mut original = object(1, (1.0, 1.0));
    original.flip_x = true;
    original.blocks_light = true;
    original.light = Some(LightSource::DEFAULT);
    original.rotation = Rotation::new(45.0).unwrap();
    original.group = Some(group(1));
    let source = with_objects(vec![original.clone()]);
    let mut target = blank();
    pasted(&copied(&source), &mut target, Placement::Offset(0.5, 0.5));
    let copy = target.active_objects()[0].clone();
    let expected = PlacedObject {
        id: copy.id,
        position: point(1.5, 1.5),
        group: None,
        ..original
    };
    assert_eq!(copy, expected);
}

#[test]
fn a_copied_group_becomes_a_new_group_and_a_lone_member_loses_it() {
    let grouped = |number, group_number| PlacedObject {
        group: Some(group(group_number)),
        ..object(number, (1.0, 1.0))
    };
    let source = with_objects(vec![
        grouped(1, 1),
        grouped(2, 1),
        grouped(3, 1),
        grouped(4, 2),
    ]);
    let mut target = blank();
    pasted(&copied(&source), &mut target, Placement::Offset(0.5, 0.5));
    let groups: Vec<Option<GroupId>> = target
        .active_objects()
        .iter()
        .map(|object| object.group)
        .collect();
    let new = groups[0];
    assert!(new.is_some() && new != Some(group(1)));
    assert_eq!(groups, [new, new, new, None]);
}

#[test]
fn shapes_take_their_erasures_along() {
    let first = square(1, (0.0, 0.0)).erased(eraser((1.0, 1.0)));
    let source = with_shapes(vec![first, square(2, (4.0, 0.0))]);
    let mut target = blank();
    pasted(&copied(&source), &mut target, Placement::Offset(0.5, 0.5));
    let shapes = layer_of(&target, LayerId::FIRST).shapes();
    assert_eq!(shapes.len(), 2);
    assert_eq!(shapes[0].bounds().min(), point(0.5, 0.5));
    assert_eq!(shapes[0].erasures(), [eraser((1.5, 1.5))]);
    assert_eq!(target.selection(), [shapes[0].id(), shapes[1].id()]);
    assert_ne!(shapes[0].id(), square(1, (0.0, 0.0)).id());
}

#[test]
fn a_wall_carries_its_door_with_new_ids() {
    let mut source = with_walls(vec![wall(1, (0.0, 0.0), 8.0, vec![door(10, 0.25)])]);
    pick_walls(&mut source, &[1], &[]);
    let mut target = blank();
    pasted(&copied(&source), &mut target, centered(4.0, 3.0));
    let walls = target.active_walls().to_vec();
    assert_eq!(walls[0].points(), [point(0.0, 3.0), point(8.0, 3.0)]);
    let opening = &walls[0].openings()[0];
    assert_eq!(opening.center, door(10, 0.25).center);
    assert_ne!(opening.id, door(10, 0.25).id);
    assert_ne!(walls[0].id(), wall(1, (0.0, 0.0), 8.0, Vec::new()).id());
    assert_eq!(target.wall_selection().walls, [walls[0].id()]);
}

#[test]
fn lights_and_areas_move_together() {
    let source = with_lighting();
    let mut target = blank();
    pasted(&copied(&source), &mut target, Placement::Offset(0.5, 0.5));
    let lights = layer_of(&target, LayerId::FOURTH).lights();
    let areas = layer_of(&target, LayerId::FOURTH).areas();
    assert_eq!(lights[0].position, point(1.5, 1.5));
    assert_eq!(areas[0].geometry.bounds().min(), point(3.5, 3.5));
    assert_eq!(target.lighting_selection().lights, [lights[0].id]);
    assert_eq!(target.lighting_selection().areas, [areas[0].id]);
}

#[test]
fn a_note_is_pasted_and_selected() {
    let source = with_note();
    let mut target = blank();
    pasted(&copied(&source), &mut target, centered(6.0, 7.0));
    let pasted_note = layer_of(&target, LayerId::FIFTH).notes()[0].clone();
    assert_eq!(pasted_note.position, point(6.0, 7.0));
    assert_eq!(pasted_note.color, note(1, (0.0, 0.0)).color);
    assert_ne!(pasted_note.id, note(1, (0.0, 0.0)).id);
    assert_eq!(target.note_selection(), Some(pasted_note.id));
}

#[test]
fn one_undo_reverts_a_paste_of_several_items() {
    let source = with_shapes(vec![square(1, (0.0, 0.0)), square(2, (4.0, 0.0))]);
    let mut target = blank();
    let before = target.document().clone();
    pasted(&copied(&source), &mut target, Placement::Offset(0.5, 0.5));
    target.undo().unwrap();
    assert_eq!(target.document(), &before);
    assert!(!target.can_undo());
}

#[test]
fn the_active_layer_wins_over_a_higher_one_of_the_same_kind() {
    let mut target = blank();
    extra_objects_layer(&mut target, 50);
    target.set_active_layer(LayerId::THIRD);
    let source = with_objects(vec![object(1, (1.0, 1.0))]);
    pasted(&copied(&source), &mut target, Placement::Offset(0.5, 0.5));
    assert_eq!(layer_of(&target, LayerId::THIRD).objects().len(), 1);
}

#[test]
fn an_active_layer_of_another_kind_gives_way_to_the_highest_usable_one() {
    let mut target = blank();
    let top = extra_objects_layer(&mut target, 50);
    target.set_active_layer(LayerId::FIRST);
    let source = with_objects(vec![object(1, (1.0, 1.0))]);
    pasted(&copied(&source), &mut target, Placement::Offset(0.5, 0.5));
    assert_eq!(target.active_layer(), Some(top));
    assert_eq!(layer_of(&target, top).objects().len(), 1);
}

#[test]
fn locked_and_hidden_layers_do_not_take_the_paste() {
    let mut target = blank();
    let hidden = extra_objects_layer(&mut target, 50);
    let locked = extra_objects_layer(&mut target, 51);
    run(
        &mut target,
        EditCommand::SetLayerVisible {
            id: hidden,
            visible: false,
        },
    );
    run(
        &mut target,
        EditCommand::SetLayerLocked {
            id: locked,
            locked: true,
        },
    );
    target.set_active_layer(locked);
    let source = with_objects(vec![object(1, (1.0, 1.0))]);
    pasted(&copied(&source), &mut target, Placement::Offset(0.5, 0.5));
    assert_eq!(target.active_layer(), Some(LayerId::THIRD));
}

#[test]
fn without_a_usable_layer_the_refusal_names_the_kind() {
    let mut target = blank();
    let id = LayerId::THIRD;
    run(
        &mut target,
        EditCommand::SetLayerLocked { id, locked: true },
    );
    let clipboard = Clipboard::Objects(vec![object(1, (1.0, 1.0))]);
    let got = refusal(&clipboard, &target, Placement::Offset(0.5, 0.5));
    assert_eq!(got, PasteRefusal::NoLayer(LayerKind::Objects));
}

fn copied_door() -> Clipboard {
    Clipboard::Opening {
        kind: OpeningKind::Window,
        width: OpeningWidth::new(2.0).unwrap(),
        sprite: OpeningSprite::WindowGlass,
        open: false,
        flip_x: false,
        flip_y: false,
    }
}

#[test]
fn an_opening_fits_into_the_wall_under_the_point_keeping_kind_and_width() {
    let mut target = with_walls(vec![wall(1, (0.0, 0.0), 8.0, Vec::new())]);
    pasted(&copied_door(), &mut target, centered(3.1, 0.2));
    let openings = target.active_walls()[0].openings().to_vec();
    assert_eq!(openings[0].kind, OpeningKind::Window);
    assert_eq!(openings[0].width.get(), 2.0);
    assert_eq!(openings[0].center.get(), 3.0 / 8.0);
    assert_eq!(target.wall_selection().openings, [openings[0].id]);
}

#[test]
fn an_opening_near_the_end_slides_to_stay_inside_the_segment() {
    let mut target = with_walls(vec![wall(1, (0.0, 0.0), 8.0, Vec::new())]);
    pasted(&copied_door(), &mut target, centered(7.9, 0.0));
    let opening = target.active_walls()[0].openings()[0].clone();
    assert_eq!(opening.center.get(), 7.0 / 8.0);
}

#[test]
fn an_opening_away_from_any_wall_is_refused() {
    let target = with_walls(vec![wall(1, (0.0, 0.0), 8.0, Vec::new())]);
    let away = refusal(&copied_door(), &target, centered(3.0, 3.0));
    assert_eq!(away, PasteRefusal::NoWall);
    let offset = refusal(&copied_door(), &target, Placement::Offset(0.5, 0.5));
    assert_eq!(offset, PasteRefusal::NoWall);
}

#[test]
fn an_opening_on_a_short_or_occupied_segment_is_refused() {
    let short = with_walls(vec![wall(1, (0.0, 0.0), 1.0, Vec::new())]);
    let got = refusal(&copied_door(), &short, centered(0.5, 0.0));
    assert_eq!(got, PasteRefusal::NoRoom);
    let taken = with_walls(vec![wall(1, (0.0, 0.0), 8.0, vec![door(10, 0.5)])]);
    let got = refusal(&copied_door(), &taken, centered(4.0, 0.0));
    assert_eq!(got, PasteRefusal::NoRoom);
}

#[test]
fn an_item_that_would_leave_the_world_refuses_the_whole_paste() {
    let far = object(2, (f32::MAX, 0.0));
    let clipboard = Clipboard::Objects(vec![object(1, (1.0, 1.0)), far]);
    let got = refusal(&clipboard, &blank(), Placement::Offset(f32::MAX, 0.0));
    assert_eq!(got, PasteRefusal::OutOfWorld);
}

#[test]
fn an_empty_clipboard_pastes_nothing() {
    let got = refusal(&Clipboard::Empty, &blank(), Placement::Offset(0.5, 0.5));
    assert_eq!(got, PasteRefusal::Nothing);
}

#[test]
fn an_open_mirrored_door_is_pasted_with_the_same_looks() {
    let decorated = Opening {
        sprite: OpeningSprite::DoorDouble,
        open: true,
        flip_x: true,
        flip_y: true,
        ..door(10, 0.5)
    };
    let mut source = with_walls(vec![wall(1, (0.0, 0.0), 8.0, vec![decorated.clone()])]);
    pick_walls(&mut source, &[], &[10]);
    let mut target = with_walls(vec![wall(2, (0.0, 0.0), 8.0, Vec::new())]);
    pasted(&copied(&source), &mut target, centered(4.0, 0.0));
    let got = target.active_walls()[0].openings()[0].clone();
    assert_eq!(
        got,
        Opening {
            id: got.id,
            ..decorated
        }
    );
}
