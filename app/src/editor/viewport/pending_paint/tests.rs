use daidalos_core::commands::EditCommand;
use daidalos_core::document::{CellSet, Color, DocumentName, FloorGeometry, Paint};
use daidalos_core::geometry::CellCoord;
use uuid::Uuid;

use super::*;

fn id(n: u128) -> ShapeId {
    ShapeId::from_uuid(Uuid::from_u128(n))
}

fn tile(n: u128, color: u8) -> AreaFill {
    let patch = CellSet::new(vec![CellCoord::new(0, 0)]).unwrap();
    let paint = Paint::Solid(Color::rgb(color, 0, 0));
    AreaFill::new(id(n), FloorGeometry::Cells(patch), Some(paint), None)
}

fn floor_with(items: Vec<AreaFill>) -> MapDocument {
    let mut map = MapDocument::new(DocumentName::new("Cripta").unwrap());
    for shape in items {
        let layer = LayerId::FIRST;
        EditCommand::AddShape { layer, shape }
            .apply(&mut map)
            .unwrap();
    }
    map
}

fn drawn(map: &MapDocument, pending: &PendingPaint) -> Vec<AreaFill> {
    let items = floor_items(&map.layers()[0], Some(pending));
    items.into_iter().cloned().collect()
}

fn pending(layer: LayerId, shapes: Vec<AreaFill>, removed: Vec<ShapeId>) -> PendingPaint {
    PendingPaint {
        layer,
        shapes,
        removed,
    }
}

#[test]
fn existing_id_is_replaced_in_place() {
    let map = floor_with(vec![tile(1, 1), tile(2, 2)]);
    let change = pending(LayerId::FIRST, vec![tile(1, 9)], vec![]);
    assert_eq!(drawn(&map, &change), vec![tile(1, 9), tile(2, 2)]);
}

#[test]
fn new_id_goes_on_top_of_the_layer() {
    let map = floor_with(vec![tile(1, 1)]);
    let change = pending(LayerId::FIRST, vec![tile(3, 3)], vec![]);
    assert_eq!(drawn(&map, &change), vec![tile(1, 1), tile(3, 3)]);
}

#[test]
fn removed_ids_disappear() {
    let map = floor_with(vec![tile(1, 1), tile(2, 2)]);
    let change = pending(LayerId::FIRST, vec![], vec![id(1)]);
    assert_eq!(drawn(&map, &change), vec![tile(2, 2)]);
}

#[test]
fn painting_of_another_layer_changes_nothing() {
    let map = floor_with(vec![tile(1, 1)]);
    let other = LayerId::from_uuid(Uuid::from_u128(7));
    let change = pending(other, vec![tile(3, 3)], vec![id(1)]);
    assert_eq!(drawn(&map, &change), vec![tile(1, 1)]);
}
