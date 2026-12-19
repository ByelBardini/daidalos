//! Copiar e recortar.

use super::*;

#[test]
fn nothing_selected_copies_and_cuts_nothing() {
    let editing = blank();
    assert_eq!(copy(&editing), Ok(None));
    assert_eq!(cut(&editing), Ok(None));
}

#[test]
fn selected_objects_are_copied_in_drawing_order() {
    let mut editing = with_objects(vec![object(1, (1.0, 1.0)), object(2, (3.0, 1.0))]);
    editing.select_objects(vec![object(2, (0.0, 0.0)).id, object(1, (0.0, 0.0)).id]);
    let expected = vec![object(1, (1.0, 1.0)), object(2, (3.0, 1.0))];
    assert_eq!(copied(&editing), Clipboard::Objects(expected));
}

#[test]
fn a_selected_wall_takes_its_own_openings_and_ignores_loose_ones() {
    let mine = wall(1, (0.0, 0.0), 8.0, vec![door(10, 0.5)]);
    let other = wall(2, (0.0, 4.0), 8.0, vec![door(20, 0.5)]);
    let mut editing = with_walls(vec![mine.clone(), other]);
    pick_walls(&mut editing, &[1], &[20]);
    assert_eq!(copied(&editing), Clipboard::Walls(vec![mine]));
}

#[test]
fn a_single_opening_without_its_wall_is_copied_as_kind_and_width() {
    let mut editing = with_walls(vec![wall(1, (0.0, 0.0), 8.0, vec![door(10, 0.5)])]);
    pick_walls(&mut editing, &[], &[10]);
    let expected = Clipboard::Opening {
        kind: OpeningKind::Door,
        width: OpeningWidth::new(2.0).unwrap(),
        sprite: OpeningSprite::DoorWood,
        open: false,
        flip_x: false,
        flip_y: false,
    };
    assert_eq!(copied(&editing), expected);
}

#[test]
fn two_openings_without_their_wall_are_refused_with_the_count() {
    let openings = vec![door(10, 0.25), door(11, 0.75)];
    let mut editing = with_walls(vec![wall(1, (0.0, 0.0), 8.0, openings)]);
    pick_walls(&mut editing, &[], &[10, 11]);
    assert_eq!(copy(&editing), Err(CopyRefusal::ManyOpenings { count: 2 }));
    assert_eq!(cut(&editing), Err(CopyRefusal::ManyOpenings { count: 2 }));
}

/// Recorta, confere que o copiado sumiu e que um só undo o devolve.
fn cut_and_undo(mut editing: MapEditing) -> MapEditing {
    let before = editing.document().clone();
    let (clipboard, command) = cut(&editing).expect("copyable").expect("selection");
    assert_eq!(clipboard, copied(&editing));
    run(&mut editing, command);
    let after = editing.document().clone();
    editing.undo().expect("undone");
    assert_eq!(editing.document(), &before);
    editing.redo().expect("redone");
    assert_eq!(editing.document(), &after);
    editing
}

#[test]
fn cutting_objects_removes_them_in_one_step() {
    let editing = cut_and_undo(with_objects(vec![object(1, (1.0, 1.0))]));
    assert_eq!(editing.active_objects(), []);
}

#[test]
fn cutting_shapes_removes_them_in_one_step() {
    let editing = cut_and_undo(with_shapes(vec![square(1, (0.0, 0.0))]));
    assert_eq!(layer_of(&editing, LayerId::FIRST).shapes(), []);
}

#[test]
fn cutting_a_wall_keeps_the_loose_opening_that_was_not_copied() {
    let other = wall(2, (0.0, 4.0), 8.0, vec![door(20, 0.5)]);
    let mut editing = with_walls(vec![wall(1, (0.0, 0.0), 8.0, Vec::new()), other.clone()]);
    pick_walls(&mut editing, &[1], &[20]);
    let editing = cut_and_undo(editing);
    assert_eq!(editing.active_walls(), [other]);
}

#[test]
fn cutting_an_opening_leaves_the_wall() {
    let mut editing = with_walls(vec![wall(1, (0.0, 0.0), 8.0, vec![door(10, 0.5)])]);
    pick_walls(&mut editing, &[], &[10]);
    let editing = cut_and_undo(editing);
    assert_eq!(
        editing.active_walls(),
        [wall(1, (0.0, 0.0), 8.0, Vec::new())]
    );
}

#[test]
fn cutting_lights_and_areas_removes_both_in_one_step() {
    let editing = cut_and_undo(with_lighting());
    assert_eq!(editing.active_lights(), []);
    assert_eq!(editing.active_areas(), []);
}

#[test]
fn cutting_a_note_removes_it() {
    let editing = cut_and_undo(with_note());
    assert_eq!(editing.active_notes(), []);
}
