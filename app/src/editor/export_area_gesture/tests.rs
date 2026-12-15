use daidalos_core::geometry::{CellCoord, PixelsPerCell};

use super::*;

fn camera() -> Camera {
    let origin = WorldPoint::new(0.0, 0.0).expect("finite");
    Camera::new(origin, PixelsPerCell::DEFAULT)
}

/// O ponto da tela da posição do mundo `(x, y)` a 100 %.
fn screen((x, y): (f32, f32)) -> ScreenPoint {
    ScreenPoint::new(x * 70.0, y * 70.0).expect("finite")
}

fn area(x: i32, y: i32, columns: u32, rows: u32) -> ExportArea {
    ExportArea::new(CellCoord::new(x, y), columns, rows).expect("valid area")
}

fn drag(draft: &mut ExportAreaDraft, from: (f32, f32), to: (f32, f32)) {
    draft.press(camera(), screen(from));
    draft.track(camera(), screen(to));
    draft.release();
}

fn dragged(from: (f32, f32), to: (f32, f32)) -> Option<ExportArea> {
    let mut draft = ExportAreaDraft::new(None);
    drag(&mut draft, from, to);
    draft.area()
}

#[test]
fn drag_covers_whole_cells_in_either_direction() {
    let expected = Some(area(0, 0, 4, 3));
    assert_eq!(dragged((0.4, 0.4), (3.2, 2.1)), expected);
    assert_eq!(dragged((3.2, 2.1), (0.4, 0.4)), expected);
}

#[test]
fn click_without_dragging_creates_nothing_and_keeps_the_area() {
    assert_eq!(dragged((5.4, 5.4), (5.42, 5.4)), None);
    let mut draft = ExportAreaDraft::new(Some(area(0, 0, 4, 3)));
    drag(&mut draft, (8.5, 8.5), (8.5, 8.5));
    assert_eq!(draft.area(), Some(area(0, 0, 4, 3)));
}

#[test]
fn dragging_outside_the_area_starts_another_one() {
    let mut draft = ExportAreaDraft::new(Some(area(0, 0, 4, 3)));
    drag(&mut draft, (6.2, 6.2), (7.8, 8.2));
    assert_eq!(draft.area(), Some(area(6, 6, 2, 3)));
}

#[test]
fn corner_handle_resizes_to_the_nearest_line() {
    let mut draft = ExportAreaDraft::new(Some(area(0, 0, 4, 3)));
    drag(&mut draft, (4.0, 3.0), (6.3, 4.8));
    assert_eq!(draft.area(), Some(area(0, 0, 6, 5)));
}

#[test]
fn side_handle_moves_only_its_side() {
    let mut draft = ExportAreaDraft::new(Some(area(0, 0, 4, 3)));
    drag(&mut draft, (0.0, 1.5), (-2.2, 9.0));
    assert_eq!(draft.area(), Some(area(-2, 0, 6, 3)));
}

#[test]
fn a_handle_stops_one_cell_from_the_opposite_side() {
    let mut draft = ExportAreaDraft::new(Some(area(0, 0, 4, 3)));
    drag(&mut draft, (4.0, 3.0), (-9.0, -9.0));
    assert_eq!(draft.area(), Some(area(0, 0, 1, 1)));
    let mut draft = ExportAreaDraft::new(Some(area(0, 0, 4, 3)));
    drag(&mut draft, (0.0, 0.0), (9.0, 9.0));
    assert_eq!(draft.area(), Some(area(3, 2, 1, 1)));
}

#[test]
fn the_area_stops_at_1000_cells_on_the_side_being_dragged() {
    assert_eq!(
        dragged((0.5, 0.5), (1500.0, 2.0)),
        Some(area(0, 0, 1000, 2))
    );
    assert_eq!(
        dragged((0.5, 0.5), (-1500.0, 2.0)),
        Some(area(-999, 0, 1000, 2))
    );
    let mut draft = ExportAreaDraft::new(Some(area(0, 0, 4, 3)));
    drag(&mut draft, (4.0, 1.5), (1500.0, 1.5));
    assert_eq!(draft.area(), Some(area(0, 0, 1000, 3)));
}

#[test]
fn cancelling_a_drag_returns_to_the_previous_area() {
    let before = Some(area(0, 0, 4, 3));
    for from in [(4.0, 3.0), (8.0, 8.0)] {
        let mut draft = ExportAreaDraft::new(before);
        draft.press(camera(), screen(from));
        draft.track(camera(), screen((12.0, 12.0)));
        assert_ne!(draft.area(), before);
        assert!(draft.cancel_drag());
        assert_eq!(draft.area(), before);
        assert!(!draft.is_dragging());
        assert!(!draft.cancel_drag());
    }
}

#[test]
fn the_handle_under_the_cursor_is_reported_without_dragging() {
    let mut draft = ExportAreaDraft::new(Some(area(0, 0, 4, 3)));
    draft.track(camera(), screen((4.0, 3.0)));
    assert_eq!(draft.handle(), Some(SelectionHandle::BottomRight));
    draft.track(camera(), screen((2.0, 2.0)));
    assert_eq!(draft.handle(), None);
    assert_eq!(draft.area(), Some(area(0, 0, 4, 3)));
}
