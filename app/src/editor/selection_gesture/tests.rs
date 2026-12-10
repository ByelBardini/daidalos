use daidalos_core::document::{
    BrushPath, BrushWidth, CellSet, Color, FloorGeometry, Paint, Softness,
};
use daidalos_core::geometry::{CellCoord, PixelsPerCell};
use uuid::Uuid;

use super::*;

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).expect("finite")
}

fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> WorldRect {
    WorldRect::from_corners(point(x0, y0), point(x1, y1))
}

fn id(n: u128) -> ShapeId {
    ShapeId::from_uuid(Uuid::from_u128(n))
}

fn room(n: u128, bounds: WorldRect) -> AreaFill {
    let geometry = ShapeGeometry::rect(bounds).expect("valid rect");
    AreaFill::new(
        id(n),
        geometry,
        Some(Paint::Solid(Color::rgb(0x8a, 0x82, 0x73))),
        None,
    )
}

fn layer<'a>(shapes: &'a [AreaFill], selected: &'a [ShapeId]) -> LayerSelection<'a> {
    LayerSelection { shapes, selected }
}

/// A 70 px por célula com a origem do mundo em (−1, −1) da tela.
fn camera() -> Camera {
    Camera::new(point(-1.0, -1.0), PixelsPerCell::DEFAULT)
}

/// Aperta, arrasta até `to` e solta.
fn gesture_to(
    shapes: &[AreaFill],
    selected: &[ShapeId],
    (from, handle): (WorldPoint, Option<SelectionHandle>),
    (to, snap, shift): (WorldPoint, bool, bool),
) -> Option<SelectionRelease> {
    let (mut gesture, _) = SelectionGesture::press(layer(shapes, selected), from, handle, false);
    gesture.drag(to, snap, shift).expect("finite");
    gesture.release(LayerId::FIRST, layer(shapes, selected))
}

fn replaced_items(release: Option<SelectionRelease>) -> Vec<AreaFill> {
    match release {
        Some(SelectionRelease::Command(EditCommand::ReplaceShapes { layer, shapes })) => {
            assert_eq!(layer, LayerId::FIRST);
            shapes
        }
        other => {
            assert!(other.is_none(), "expected a ReplaceShapes, got {other:?}");
            Vec::new()
        }
    }
}

fn replaced(release: Option<SelectionRelease>) -> Vec<(ShapeId, WorldRect)> {
    replaced_items(release)
        .iter()
        .map(|item| (item.id(), item.bounds()))
        .collect()
}

#[test]
fn click_on_the_common_area_picks_the_shape_on_top() {
    let shapes = [
        room(1, rect(0.0, 0.0, 4.0, 4.0)),
        room(2, rect(2.0, 2.0, 6.0, 6.0)),
    ];
    let (gesture, selection) =
        SelectionGesture::press(layer(&shapes, &[]), point(3.0, 3.0), None, false);
    assert_eq!(selection, Some(vec![id(2)]));
    assert!(
        matches!(gesture, SelectionGesture::Moving { .. }),
        "{gesture:?}"
    );
}

#[test]
fn shape_of_another_layer_under_the_point_is_an_empty_click() {
    // Só as formas da camada ativa entram no `LayerSelection`.
    let (gesture, selection) =
        SelectionGesture::press(layer(&[], &[id(9)]), point(3.0, 3.0), None, false);
    assert_eq!(selection, Some(Vec::new()));
    assert!(gesture.marquee().is_some(), "{gesture:?}");
}

#[test]
fn shift_click_takes_a_selected_shape_out_and_puts_another_in() {
    let shapes = [
        room(1, rect(0.0, 0.0, 2.0, 2.0)),
        room(2, rect(4.0, 0.0, 6.0, 2.0)),
    ];
    let selected = [id(1), id(2)];
    let (_, out) = SelectionGesture::press(layer(&shapes, &selected), point(1.0, 1.0), None, true);
    assert_eq!(out, Some(vec![id(2)]));
    let (_, into) = SelectionGesture::press(layer(&shapes, &[id(2)]), point(1.0, 1.0), None, true);
    assert_eq!(into, Some(vec![id(2), id(1)]));
}

#[test]
fn click_on_a_selected_shape_keeps_the_selection_to_move_it() {
    let shapes = [
        room(1, rect(0.0, 0.0, 2.0, 2.0)),
        room(2, rect(4.0, 0.0, 6.0, 2.0)),
    ];
    let selected = [id(1), id(2)];
    let (_, selection) =
        SelectionGesture::press(layer(&shapes, &selected), point(1.0, 1.0), None, false);
    assert_eq!(selection, None);
}

#[test]
fn empty_click_with_shift_keeps_the_selection() {
    let shapes = [room(1, rect(0.0, 0.0, 2.0, 2.0))];
    let (_, selection) =
        SelectionGesture::press(layer(&shapes, &[id(1)]), point(5.0, 5.0), None, true);
    assert_eq!(selection, None);
}

#[test]
fn box_touching_only_the_edge_of_a_rectangle_selects_it() {
    let shapes = [
        room(1, rect(2.0, 0.0, 4.0, 2.0)),
        room(2, rect(9.0, 9.0, 10.0, 10.0)),
    ];
    let release = gesture_to(
        &shapes,
        &[],
        (point(0.0, 0.0), None),
        (point(2.0, 2.0), false, false),
    );
    assert_eq!(release, Some(SelectionRelease::Select(vec![id(1)])));
}

#[test]
fn box_with_shift_adds_to_the_selection() {
    let shapes = [
        room(1, rect(2.0, 0.0, 4.0, 2.0)),
        room(2, rect(9.0, 9.0, 10.0, 10.0)),
    ];
    let (mut gesture, cleared) =
        SelectionGesture::press(layer(&shapes, &[id(2)]), point(0.0, 0.0), None, true);
    assert_eq!(cleared, None);
    gesture.drag(point(3.0, 1.0), false, false).expect("finite");
    let release = gesture.release(LayerId::FIRST, layer(&shapes, &[id(2)]));
    assert_eq!(release, Some(SelectionRelease::Select(vec![id(2), id(1)])));
}

#[test]
fn click_on_the_empty_area_selects_nothing_on_release() {
    let shapes = [room(1, rect(2.0, 0.0, 4.0, 2.0))];
    let release = gesture_to(
        &shapes,
        &[],
        (point(8.0, 8.0), None),
        (point(8.0, 8.0), false, false),
    );
    assert_eq!(release, None);
}

#[test]
fn move_with_snap_rounds_the_offset_to_half_a_cell() {
    let shapes = [
        room(1, rect(2.0, 2.0, 4.0, 4.0)),
        room(2, rect(5.0, 2.0, 6.0, 3.0)),
    ];
    let (mut gesture, _) = SelectionGesture::press(
        layer(&shapes, &[id(1), id(2)]),
        point(3.0, 3.0),
        None,
        false,
    );
    gesture.drag(point(4.3, 3.2), true, false).expect("finite");
    assert_eq!(
        gesture,
        SelectionGesture::Moving {
            start: point(3.0, 3.0),
            delta: (1.5, 0.0)
        }
    );
    let release = gesture.release(LayerId::FIRST, layer(&shapes, &[id(1), id(2)]));
    assert_eq!(
        replaced(release),
        vec![
            (id(1), rect(3.5, 2.0, 5.5, 4.0)),
            (id(2), rect(6.5, 2.0, 7.5, 3.0))
        ]
    );
}

#[test]
fn move_without_snap_keeps_the_raw_offset() {
    let shapes = [room(1, rect(2.0, 2.0, 4.0, 4.0))];
    let (mut gesture, _) =
        SelectionGesture::press(layer(&shapes, &[id(1)]), point(3.0, 3.0), None, false);
    gesture.drag(point(4.3, 3.2), false, false).expect("finite");
    let raw = matches!(
        gesture,
        SelectionGesture::Moving { delta: (dx, dy), .. }
            if (dx - 1.3).abs() < 1e-5 && (dy - 0.2).abs() < 1e-5
    );
    assert!(raw, "{gesture:?}");
}

#[test]
fn move_back_to_the_start_makes_no_command() {
    let shapes = [room(1, rect(2.0, 2.0, 4.0, 4.0))];
    let release = gesture_to(
        &shapes,
        &[id(1)],
        (point(3.0, 3.0), None),
        (point(3.1, 3.1), true, false),
    );
    assert_eq!(release, None);
}

#[test]
fn corner_handle_stretches_the_selection_and_shift_keeps_the_ratio() {
    let shapes = [room(1, rect(1.0, 1.0, 9.0, 7.0))];
    let corner = (point(9.0, 7.0), Some(SelectionHandle::BottomRight));
    let free = gesture_to(&shapes, &[id(1)], corner, (point(13.0, 7.0), true, false));
    assert_eq!(replaced(free), vec![(id(1), rect(1.0, 1.0, 13.0, 7.0))]);
    let kept = gesture_to(&shapes, &[id(1)], corner, (point(13.0, 7.0), true, true));
    assert_eq!(replaced(kept), vec![(id(1), rect(1.0, 1.0, 13.0, 10.0))]);
}

#[test]
fn side_handle_moves_only_its_side() {
    let shapes = [room(1, rect(1.0, 1.0, 9.0, 7.0))];
    let top = (point(5.0, 1.0), Some(SelectionHandle::Top));
    let release = gesture_to(&shapes, &[id(1)], top, (point(20.0, -1.2), true, true));
    assert_eq!(replaced(release), vec![(id(1), rect(1.0, -1.0, 9.0, 7.0))]);
}

#[test]
fn handle_dragged_past_the_opposite_side_stops_at_half_a_cell() {
    let shapes = [room(1, rect(1.0, 1.0, 9.0, 7.0))];
    let right = (point(9.0, 4.0), Some(SelectionHandle::Right));
    let release = gesture_to(&shapes, &[id(1)], right, (point(-5.0, 4.0), false, false));
    assert_eq!(replaced(release), vec![(id(1), rect(1.0, 1.0, 1.5, 7.0))]);
}

#[test]
fn resize_fits_every_selected_shape_into_the_new_box() {
    let shapes = [
        room(1, rect(0.0, 0.0, 2.0, 2.0)),
        room(2, rect(2.0, 2.0, 4.0, 4.0)),
    ];
    let corner = (point(4.0, 4.0), Some(SelectionHandle::BottomRight));
    let release = gesture_to(
        &shapes,
        &[id(1), id(2)],
        corner,
        (point(8.0, 4.0), true, false),
    );
    assert_eq!(
        replaced(release),
        vec![
            (id(1), rect(0.0, 0.0, 4.0, 2.0)),
            (id(2), rect(4.0, 2.0, 8.0, 4.0))
        ]
    );
}

#[test]
fn handle_under_finds_the_corner_within_6_px_of_screen() {
    let shapes = [room(1, rect(1.0, 1.0, 9.0, 7.0))];
    let selected = [id(1)];
    let selection = layer(&shapes, &selected);
    // (9, 7) do mundo cai em (700, 560) da tela.
    let near = ScreenPoint::new(704.0, 563.0).expect("finite");
    assert_eq!(
        selection.handle_under(camera(), near),
        Some(SelectionHandle::BottomRight)
    );
    let far = ScreenPoint::new(707.0, 560.0).expect("finite");
    assert_eq!(selection.handle_under(camera(), far), None);
    assert_eq!(layer(&shapes, &[]).handle_under(camera(), near), None);
}

#[test]
fn hover_shows_move_over_a_selected_shape_and_resize_on_a_handle() {
    let shapes = [
        room(1, rect(1.0, 1.0, 9.0, 7.0)),
        room(2, rect(10.0, 1.0, 12.0, 3.0)),
    ];
    let selected = [id(1)];
    let selection = layer(&shapes, &selected);
    assert_eq!(
        selection.hover_cursor(point(2.0, 2.0), None),
        Some(SelectionCursor::Move)
    );
    assert_eq!(selection.hover_cursor(point(11.0, 2.0), None), None);
    let top = Some(SelectionHandle::Top);
    let cursor = selection
        .hover_cursor(point(5.0, 1.0), top)
        .map(SelectionCursor::class);
    assert_eq!(cursor, Some("editor-viewport--resize-ns"));
}

#[test]
fn delete_and_backspace_remove_the_selection_and_escape_clears() {
    assert_eq!(selection_key(&Key::Backspace), Some(SelectionKey::Delete));
    assert_eq!(selection_key(&Key::Escape), Some(SelectionKey::Clear));
    assert_eq!(
        remove_selected(LayerId::FIRST, &[id(1), id(2)]),
        Some(EditCommand::RemoveShapes {
            layer: LayerId::FIRST,
            ids: vec![id(1), id(2)]
        })
    );
}

fn dab(x: f32, y: f32, width: f32) -> BrushPath {
    let width = BrushWidth::new(width).expect("valid width");
    BrushPath::new(vec![point(x, y)], width, Softness::DEFAULT).expect("one point")
}

fn painted(n: u128, geometry: impl Into<FloorGeometry>) -> AreaFill {
    let paint = Paint::Solid(Color::rgb(0x6f, 0x7f, 0x4f));
    AreaFill::new(id(n), geometry, Some(paint), None)
}

/// Um traço e um canteiro de células por cima de `(0,0)-(2,2)`.
fn paint_over() -> [AreaFill; 2] {
    let cells = CellSet::new(vec![CellCoord::new(0, 0)]).expect("one cell");
    [
        painted(8, FloorGeometry::Brush(dab(1.0, 1.0, 2.0))),
        painted(9, FloorGeometry::Cells(cells)),
    ]
}

#[test]
fn click_and_box_over_a_stroke_and_cells_select_nothing() {
    let items = paint_over();
    let (gesture, selection) =
        SelectionGesture::press(layer(&items, &[]), point(0.5, 0.5), None, false);
    assert_eq!(selection, None);
    assert!(gesture.marquee().is_some(), "{gesture:?}");
    let release = gesture_to(
        &items,
        &[],
        (point(-1.0, -1.0), None),
        (point(3.0, 3.0), false, false),
    );
    assert_eq!(release, Some(SelectionRelease::Select(Vec::new())));
}

#[test]
fn shape_under_a_stroke_is_still_picked_by_click_and_box() {
    let [stroke, cells] = paint_over();
    let items = [room(1, rect(0.0, 0.0, 2.0, 2.0)), stroke, cells];
    let (_, selection) = SelectionGesture::press(layer(&items, &[]), point(0.5, 0.5), None, false);
    assert_eq!(selection, Some(vec![id(1)]));
    let release = gesture_to(
        &items,
        &[],
        (point(-1.0, -1.0), None),
        (point(3.0, 3.0), false, false),
    );
    assert_eq!(release, Some(SelectionRelease::Select(vec![id(1)])));
}

#[test]
fn a_stroke_left_in_the_selection_does_not_widen_the_box() {
    let items = [
        room(1, rect(4.0, 4.0, 6.0, 6.0)),
        painted(8, FloorGeometry::Brush(dab(1.0, 1.0, 2.0))),
    ];
    let selected = [id(1), id(8)];
    assert_eq!(
        layer(&items, &selected).bounds(),
        Some(rect(4.0, 4.0, 6.0, 6.0))
    );
}

#[test]
fn click_in_the_hole_of_an_erased_shape_does_not_select_it() {
    let items = [room(1, rect(0.0, 0.0, 6.0, 6.0)).erased(dab(2.0, 2.0, 2.0))];
    let (_, in_the_hole) =
        SelectionGesture::press(layer(&items, &[]), point(2.0, 2.0), None, false);
    assert_eq!(in_the_hole, None);
    let (_, on_the_paint) =
        SelectionGesture::press(layer(&items, &[]), point(5.0, 5.0), None, false);
    assert_eq!(on_the_paint, Some(vec![id(1)]));
}

#[test]
fn moving_an_erased_shape_carries_its_cut_along() {
    let items = [room(1, rect(2.0, 2.0, 6.0, 6.0)).erased(dab(3.0, 3.0, 1.0))];
    let release = gesture_to(
        &items,
        &[id(1)],
        (point(5.0, 5.0), None),
        (point(7.0, 5.0), true, false),
    );
    let shapes = replaced_items(release);
    assert_eq!(shapes[0].bounds(), rect(4.0, 2.0, 8.0, 6.0));
    assert_eq!(shapes[0].erasures(), [dab(5.0, 3.0, 1.0)]);
}
