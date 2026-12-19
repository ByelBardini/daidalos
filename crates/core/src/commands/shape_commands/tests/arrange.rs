use super::*;
use crate::document::{Layer, LayerName};

fn arrange(order: &[(usize, u128)]) -> EditCommand {
    EditCommand::ArrangeShapes {
        layer: LayerId::FIRST,
        order: order.iter().map(|&(at, id)| (at, shape_id(id))).collect(),
    }
}

fn assert_refused(before: &MapDocument, command: EditCommand, expected: &CommandError) {
    let mut document = before.clone();
    assert_eq!(&command.apply(&mut document).unwrap_err(), expected);
    assert_eq!(&document, before);
}

#[test]
fn arrange_to_the_top_keeps_the_others_in_order_and_the_inverse_restores_it() {
    let before = floor_with(&[1, 2, 3, 4]);
    let after = apply_and_undo(&before, arrange(&[(2, 1), (3, 3)]));
    assert_eq!(floor_ids(&after), [2, 4, 1, 3].map(shape_id));
}

#[test]
fn arrange_to_the_bottom_with_positions_out_of_order_sorts_them() {
    let before = floor_with(&[1, 2, 3, 4]);
    let after = apply_and_undo(&before, arrange(&[(1, 4), (0, 2)]));
    assert_eq!(floor_ids(&after), [2, 4, 1, 3].map(shape_id));
}

#[test]
fn arrange_with_an_unknown_shape_is_refused() {
    let missing = CommandError::ShapeNotFound { id: shape_id(9) };
    assert_refused(&floor_with(&[1, 2]), arrange(&[(0, 2), (1, 9)]), &missing);
}

#[test]
fn arrange_on_a_locked_layer_is_refused() {
    let before = locked(floor_with(&[1, 2]));
    let refused = CommandError::LayerLocked { id: LayerId::FIRST };
    assert_refused(&before, arrange(&[(0, 2)]), &refused);
}

#[test]
fn arrange_of_shapes_on_a_walls_layer_is_refused() {
    let mut before = floor_with(&[1]);
    let name = LayerName::new("Paredes").unwrap();
    before
        .layers_mut()
        .push(Layer::walls_layer(LayerId::SECOND, name));
    let command = EditCommand::ArrangeShapes {
        layer: LayerId::SECOND,
        order: vec![(0, shape_id(1))],
    };
    let refused = CommandError::WrongLayerKind {
        id: LayerId::SECOND,
        expected: "floor",
    };
    assert_refused(&before, command, &refused);
}

#[test]
fn arrange_with_the_same_shape_twice_is_refused() {
    let repeated = CommandError::DuplicateId {
        id: shape_id(1).as_uuid(),
    };
    assert_refused(&floor_with(&[1, 2]), arrange(&[(0, 1), (1, 1)]), &repeated);
}

#[test]
fn arrange_to_a_repeated_or_missing_position_is_refused() {
    let before = floor_with(&[1, 2]);
    for (order, index) in [([(1, 1), (1, 2)], 1), ([(0, 1), (2, 2)], 2)] {
        let refused = CommandError::ObjectPositionOutOfRange { index, len: 2 };
        assert_refused(&before, arrange(&order), &refused);
    }
}
