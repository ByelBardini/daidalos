use daidalos_core::document::{
    BrushPath, BrushWidth, Color, DocumentName, MapDocument, Paint, Softness,
};
use daidalos_core::geometry::{ShapeGeometry, WorldRect};
use uuid::Uuid;

use super::*;
use crate::editor::map_editing::MapEditing;

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).expect("finite")
}

fn id(number: u128) -> ShapeId {
    ShapeId::from_uuid(Uuid::from_u128(number))
}

fn ink() -> Paint {
    Paint::Solid(Color::rgb(1, 2, 3))
}

fn room(number: u128, min: (f32, f32), max: (f32, f32)) -> AreaFill {
    let bounds = WorldRect::from_corners(point(min.0, min.1), point(max.0, max.1));
    let rect = ShapeGeometry::rect(bounds).expect("has area");
    AreaFill::new(id(number), rect, Some(ink()), None)
}

fn tiles(number: u128, cells: &[(i32, i32)]) -> AreaFill {
    let cells = cells.iter().map(|&(x, y)| CellCoord::new(x, y)).collect();
    let set = CellSet::new(cells).expect("unique");
    AreaFill::new(id(number), FloorGeometry::Cells(set), Some(ink()), None)
}

fn dab(number: u128, at: (f32, f32), width: f32) -> AreaFill {
    let width = BrushWidth::new(width).expect("in range");
    let path = BrushPath::new(vec![point(at.0, at.1)], width, Softness::DEFAULT).expect("a point");
    AreaFill::new(id(number), FloorGeometry::Brush(path), Some(ink()), None)
}

fn settings(mode: EraserMode) -> PaintSettings {
    PaintSettings {
        eraser_mode: mode,
        eraser_width: BrushWidth::new(1.0).expect("in range"),
        eraser_softness: Softness::new(0.3).expect("in range"),
        ..PaintSettings::default()
    }
}

fn dragged(mode: EraserMode, path: &[(f32, f32)], shapes: &[AreaFill]) -> EraserStroke {
    let first = point(path[0].0, path[0].1);
    let mut stroke = EraserStroke::start(&settings(mode), first, shapes);
    for &(x, y) in &path[1..] {
        stroke.extend(point(x, y), shapes);
    }
    stroke
}

fn removed_by(path: &[(f32, f32)], shapes: &[AreaFill]) -> Vec<ShapeId> {
    dragged(EraserMode::Item, path, shapes)
        .preview(shapes)
        .removed
}

fn map_with(shapes: &[AreaFill]) -> MapEditing {
    let mut document = MapDocument::new(DocumentName::new("Cripta").expect("valid"));
    for shape in shapes {
        EditCommand::AddShape {
            layer: LayerId::FIRST,
            shape: shape.clone(),
        }
        .apply(&mut document)
        .expect("floor layer");
    }
    MapEditing::new(document)
}

/// Aplica o comando do arraste e confere que um undo devolve tudo.
fn applied_then_undone(command: EditCommand, shapes: &[AreaFill]) -> MapDocument {
    let mut editing = map_with(shapes);
    let before = editing.document().clone();
    editing.execute(command).expect("accepted");
    let after = editing.document().clone();
    assert!(editing.undo().expect("undo"));
    assert_eq!(editing.document(), &before);
    after
}

fn floor_of(document: &MapDocument) -> Vec<AreaFill> {
    let layer = document.layer(LayerId::FIRST).expect("floor");
    layer.shapes().to_vec()
}

#[test]
fn piece_eraser_cuts_only_what_it_touches_in_one_step() {
    let shapes = [
        room(1, (0.0, 0.0), (2.0, 2.0)),
        room(2, (3.0, 0.0), (5.0, 2.0)),
        room(3, (20.0, 20.0), (22.0, 22.0)),
    ];
    let stroke = dragged(EraserMode::Piece, &[(1.0, 1.0), (4.0, 1.0)], &shapes);
    let path = BrushPath::new(
        vec![point(1.0, 1.0), point(4.0, 1.0)],
        BrushWidth::new(1.0).expect("in range"),
        Softness::new(0.3).expect("in range"),
    )
    .expect("two points");
    let cut = [shapes[0].erased(path.clone()), shapes[1].erased(path)];
    assert_eq!(stroke.preview(&shapes).replaced, cut);
    let command = stroke.finish(LayerId::FIRST, &shapes).expect("touched two");
    let after = applied_then_undone(command, &shapes);
    assert_eq!(
        floor_of(&after),
        [cut[0].clone(), cut[1].clone(), shapes[2].clone()]
    );
}

#[test]
fn nothing_under_the_cursor_gives_no_command_in_either_mode() {
    let shapes = [room(1, (0.0, 0.0), (2.0, 2.0))];
    for mode in [EraserMode::Piece, EraserMode::Item] {
        let stroke = dragged(mode, &[(9.0, 9.0), (12.0, 9.0)], &shapes);
        assert!(stroke.preview(&shapes).is_empty(), "{mode:?}");
        assert_eq!(stroke.finish(LayerId::FIRST, &shapes), None, "{mode:?}");
    }
}

#[test]
fn item_eraser_takes_only_the_top_item_at_a_point() {
    let shapes = [
        room(1, (0.0, 0.0), (4.0, 4.0)),
        room(2, (0.0, 0.0), (4.0, 4.0)),
    ];
    let stroke = dragged(
        EraserMode::Item,
        &[(1.0, 1.0), (2.0, 2.0), (1.0, 1.0)],
        &shapes,
    );
    let command = stroke.finish(LayerId::FIRST, &shapes).expect("one marked");
    assert_eq!(
        command,
        EditCommand::RemoveShapes {
            layer: LayerId::FIRST,
            ids: vec![id(2)]
        }
    );
    let after = applied_then_undone(command, &shapes);
    assert_eq!(floor_of(&after), [shapes[0].clone()]);
}

#[test]
fn item_below_goes_only_where_nothing_marked_covered_it() {
    let shapes = [
        room(1, (0.0, 0.0), (6.0, 2.0)),
        room(2, (0.0, 0.0), (2.0, 2.0)),
    ];
    assert_eq!(removed_by(&[(1.0, 1.0)], &shapes), [id(2)]);
    assert_eq!(
        removed_by(&[(1.0, 1.0), (4.0, 1.0)], &shapes),
        [id(1), id(2)]
    );
}

#[test]
fn fast_item_drag_does_not_jump_over_a_thin_item() {
    let shapes = [dab(1, (5.0, 0.0), 0.25)];
    assert_eq!(removed_by(&[(0.0, 0.0), (10.0, 0.0)], &shapes), [id(1)]);
}

#[test]
fn a_hole_of_the_piece_eraser_lets_the_item_below_be_taken() {
    let hole = BrushPath::new(
        vec![point(1.0, 1.0)],
        BrushWidth::new(1.0).expect("in range"),
        Softness::DEFAULT,
    )
    .expect("a point");
    let shapes = [
        room(1, (0.0, 0.0), (2.0, 2.0)),
        room(2, (0.0, 0.0), (2.0, 2.0)).erased(hole),
    ];
    assert_eq!(removed_by(&[(1.0, 1.0)], &shapes), [id(1)]);
}

#[test]
fn one_cell_of_a_three_cell_item_goes_alone() {
    let shapes = [tiles(1, &[(0, 0), (1, 0), (2, 0)])];
    let stroke = dragged(EraserMode::Item, &[(1.5, 0.5)], &shapes);
    let command = stroke.finish(LayerId::FIRST, &shapes).expect("one cell");
    let left = tiles(1, &[(0, 0), (2, 0)]);
    assert_eq!(
        command,
        EditCommand::ReplaceShapes {
            layer: LayerId::FIRST,
            shapes: vec![left.clone()]
        }
    );
    assert_eq!(floor_of(&applied_then_undone(command, &shapes)), [left]);
}

#[test]
fn cell_item_left_without_cells_is_removed() {
    let shapes = [tiles(1, &[(0, 0), (1, 0)])];
    assert_eq!(removed_by(&[(0.5, 0.5), (1.5, 0.5)], &shapes), [id(1)]);
}

#[test]
fn point_on_the_edge_of_the_only_cell_still_takes_it() {
    let shapes = [tiles(1, &[(0, 0)])];
    assert_eq!(removed_by(&[(1.0, 0.5)], &shapes), [id(1)]);
}

#[test]
fn cells_and_whole_items_leave_in_a_single_undo_step() {
    let shapes = [tiles(1, &[(0, 0), (1, 0)]), room(2, (3.0, 0.0), (5.0, 1.0))];
    // Desce da primeira célula e sobe na sala sem passar pela segunda.
    let around = [(0.5, 0.5), (0.5, 3.0), (4.0, 3.0), (4.0, 0.5)];
    let stroke = dragged(EraserMode::Item, &around, &shapes);
    let command = stroke.finish(LayerId::FIRST, &shapes).expect("two kinds");
    assert!(matches!(&command, EditCommand::Batch(steps) if steps.len() == 2));
    let after = applied_then_undone(command, &shapes);
    assert_eq!(floor_of(&after), [tiles(1, &[(1, 0)])]);
}
