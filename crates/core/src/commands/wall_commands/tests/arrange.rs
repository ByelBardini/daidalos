use super::*;

fn arrange(layer: LayerId, order: &[(usize, u128)]) -> EditCommand {
    EditCommand::ArrangeWalls {
        layer,
        order: order.iter().map(|&(at, id)| (at, wall_id(id))).collect(),
    }
}

fn assert_refused(before: &MapDocument, command: EditCommand, expected: &CommandError) {
    let mut document = before.clone();
    assert_eq!(&command.apply(&mut document).unwrap_err(), expected);
    assert_eq!(&document, before);
}

#[test]
fn arrange_to_the_top_keeps_the_others_in_order_and_the_inverse_restores_it() {
    let before = document_with_walls(&[1, 2, 3, 4]);
    let mut document = before.clone();
    let inverse = arrange(WALLS, &[(2, 1), (3, 3)])
        .apply(&mut document)
        .unwrap();
    assert_eq!(wall_ids(&document), [2, 4, 1, 3].map(wall_id));
    inverse.apply(&mut document).unwrap();
    assert_eq!(document, before);
}

#[test]
fn arrange_to_the_bottom_takes_the_walls_under_the_others() {
    let mut document = document_with_walls(&[1, 2, 3]);
    arrange(WALLS, &[(0, 3)]).apply(&mut document).unwrap();
    assert_eq!(wall_ids(&document), [3, 1, 2].map(wall_id));
}

#[test]
fn arrange_with_an_unknown_wall_is_refused() {
    let missing = CommandError::WallNotFound { id: wall_id(9) };
    let before = document_with_walls(&[1, 2]);
    assert_refused(&before, arrange(WALLS, &[(0, 2), (1, 9)]), &missing);
}

#[test]
fn arrange_on_a_locked_layer_is_refused() {
    let mut before = document_with_walls(&[1, 2]);
    set_locked(&mut before, true);
    let refused = CommandError::LayerLocked { id: WALLS };
    assert_refused(&before, arrange(WALLS, &[(0, 2)]), &refused);
}

#[test]
fn arrange_of_walls_on_the_floor_layer_is_refused() {
    let before = document_with_walls(&[1]);
    let refused = CommandError::WrongLayerKind {
        id: LayerId::FIRST,
        expected: "walls",
    };
    assert_refused(&before, arrange(LayerId::FIRST, &[(0, 1)]), &refused);
}

#[test]
fn arrange_with_the_same_wall_twice_or_a_bad_position_is_refused() {
    let before = document_with_walls(&[1, 2]);
    let repeated = CommandError::DuplicateId {
        id: wall_id(1).as_uuid(),
    };
    assert_refused(&before, arrange(WALLS, &[(0, 1), (1, 1)]), &repeated);
    let beyond = CommandError::ObjectPositionOutOfRange { index: 2, len: 2 };
    assert_refused(&before, arrange(WALLS, &[(2, 1)]), &beyond);
}
