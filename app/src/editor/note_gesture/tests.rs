use daidalos_core::document::{DocumentName, MapDocument};
use daidalos_core::geometry::PixelsPerCell;
use uuid::Uuid;

use super::*;
use crate::editor::camera::Camera;
use crate::editor::map_editing::MapEditing;

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).expect("finite")
}

fn id(number: u128) -> NoteId {
    NoteId::from_uuid(Uuid::from_u128(number))
}

fn note(number: u128, x: f32, y: f32) -> Note {
    new_note(id(number), point(x, y))
}

fn camera_at(pixels_per_cell: f32) -> Camera {
    let zoom = PixelsPerCell::new(pixels_per_cell).expect("zoom in range");
    Camera::new(point(0.0, 0.0), zoom)
}

fn at(x: f32, y: f32) -> ScreenPoint {
    ScreenPoint::new(x, y).expect("finite")
}

fn camera() -> Camera {
    camera_at(70.0)
}

/// O pino em (2, 2), apertado no centro (140, 140 na tela).
fn held(notes: &[Note], revision: u64) -> NoteGesture {
    NoteGesture::press(notes, camera(), at(140.0, 140.0), revision).expect("a pin is there")
}

#[test]
fn a_new_note_is_empty_with_the_note_icon_and_the_default_color() {
    let made = new_note(id(7), point(3.0, 5.0));
    assert_eq!(made.id, id(7));
    assert_eq!(made.position, point(3.0, 5.0));
    assert_eq!(made.text.as_str(), "");
    assert_eq!(made.icon, NoteIcon::Note);
    assert_eq!(made.color.to_hex(), "#d8b25a");
}

#[test]
fn a_point_on_the_pin_picks_its_note() {
    let notes = [note(1, 2.0, 2.0)];
    assert_eq!(note_under(&notes, camera(), at(140.0, 140.0)), Some(id(1)));
}

#[test]
fn a_point_on_the_empty_map_picks_nothing() {
    let notes = [note(1, 2.0, 2.0)];
    assert_eq!(note_under(&notes, camera(), at(400.0, 400.0)), None);
}

#[test]
fn of_two_overlapping_pins_the_top_one_wins() {
    let notes = [note(1, 2.0, 2.0), note(2, 2.1, 2.0)];
    assert_eq!(note_under(&notes, camera(), at(142.0, 140.0)), Some(id(2)));
}

#[test]
fn the_reach_is_the_same_in_screen_pixels_at_25_and_400_percent() {
    let notes = [note(1, 2.0, 2.0)];
    for pixels_per_cell in [17.5, 280.0] {
        let zoomed = camera_at(pixels_per_cell);
        let center = 2.0 * pixels_per_cell;
        let inside = at(center + 14.0, center - 14.0);
        let outside = at(center + 16.0, center);
        assert_eq!(note_under(&notes, zoomed, inside), Some(id(1)));
        assert_eq!(note_under(&notes, zoomed, outside), None);
    }
}

#[test]
fn removing_without_a_selection_is_no_command() {
    assert_eq!(remove_note(LayerId::FIFTH, None), None);
}

#[test]
fn removing_the_selected_note_names_it() {
    let expected = EditCommand::RemoveNotes {
        layer: LayerId::FIFTH,
        ids: vec![id(4)],
    };
    assert_eq!(remove_note(LayerId::FIFTH, Some(id(4))), Some(expected));
}

#[test]
fn a_press_off_every_pin_starts_no_gesture() {
    let notes = [note(1, 2.0, 2.0)];
    assert_eq!(
        NoteGesture::press(&notes, camera(), at(400.0, 400.0), 0),
        None
    );
}

#[test]
fn a_press_without_moving_changes_nothing() {
    let notes = [note(1, 2.0, 2.0)];
    let gesture = held(&notes, 0);
    assert_eq!(gesture.id(), id(1));
    assert_eq!(gesture.moved(&notes, 0), None);
}

#[test]
fn three_pixels_are_still_a_click() {
    let notes = [note(1, 2.0, 2.0)];
    let mut gesture = held(&notes, 0);
    gesture.drag(camera(), at(143.0, 140.0), false).unwrap();
    assert!(!gesture.is_dragging());
    assert_eq!(gesture.moved(&notes, 0), None);
}

#[test]
fn past_three_pixels_the_note_follows_the_cursor() {
    let notes = [note(1, 2.0, 2.0)];
    let mut gesture = held(&notes, 0);
    gesture.drag(camera(), at(147.0, 140.0), false).unwrap();
    let moved = gesture.moved(&notes, 0).expect("the pin moved");
    assert!((moved.position.x() - 2.1).abs() < 1e-4, "{moved:?}");
}

#[test]
fn once_dragging_coming_back_near_the_press_is_still_a_drag() {
    let notes = [note(1, 2.0, 2.0)];
    let mut gesture = held(&notes, 0);
    gesture.drag(camera(), at(280.0, 140.0), false).unwrap();
    gesture.drag(camera(), at(140.0, 140.0), false).unwrap();
    assert!(gesture.is_dragging());
    assert_eq!(gesture.moved(&notes, 0), None);
}

#[test]
fn with_snap_the_displacement_is_rounded_to_the_grid() {
    let notes = [note(1, 2.0, 2.0)];
    let mut gesture = held(&notes, 0);
    gesture.drag(camera(), at(284.0, 143.0), true).unwrap();
    let moved = gesture.moved(&notes, 0).expect("the pin moved");
    assert_eq!(moved.position, point(4.0, 2.0));
}

#[test]
fn an_undo_in_the_middle_of_the_drag_gives_the_gesture_up() {
    let notes = [note(1, 2.0, 2.0)];
    let mut gesture = held(&notes, 3);
    gesture.drag(camera(), at(280.0, 140.0), true).unwrap();
    assert_eq!(gesture.moved(&notes, 4), None);
}

#[test]
fn a_note_that_left_the_layer_is_not_moved() {
    let notes = [note(1, 2.0, 2.0)];
    let mut gesture = held(&notes, 0);
    gesture.drag(camera(), at(280.0, 140.0), true).unwrap();
    assert_eq!(gesture.moved(&[], 0), None);
}

#[test]
fn a_note_selection_survives_in_select_and_note_but_not_a_switch() {
    assert!(keeps_selection(EditorTool::Select, false, true));
    assert!(keeps_selection(EditorTool::Note, false, true));
    assert!(!keeps_selection(EditorTool::Select, true, true));
    assert!(!keeps_selection(EditorTool::Note, true, true));
    assert!(!keeps_selection(EditorTool::Hand, false, true));
}

#[test]
fn other_selections_stay_only_in_select() {
    assert!(keeps_selection(EditorTool::Select, true, false));
    assert!(!keeps_selection(EditorTool::Note, false, false));
    assert!(!keeps_selection(EditorTool::Rectangle, false, false));
}

#[test]
fn a_deleted_note_comes_back_with_the_same_number() {
    let name = DocumentName::new("Cripta").expect("valid name");
    let mut editing = MapEditing::new(MapDocument::new(name));
    let layer = LayerId::FIFTH;
    let notes = vec![note(1, 0.0, 0.0), note(2, 1.0, 0.0), note(3, 2.0, 0.0)];
    let add = EditCommand::AddNotes {
        layer,
        notes: notes.clone(),
    };
    editing.execute(add).unwrap();
    let remove = remove_note(layer, Some(id(2))).expect("a command");
    editing.execute(remove).unwrap();
    editing.undo().unwrap();
    let numbered = daidalos_core::document::numbered_notes(editing.document());
    let second = numbered.iter().find(|one| one.note.id == id(2)).unwrap();
    assert_eq!(second.number, 2);
}
