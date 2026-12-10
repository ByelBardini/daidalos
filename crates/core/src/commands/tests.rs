use super::fixtures::{document_with_layers, layer, layer_id};
use super::*;

fn hide(id: LayerId) -> EditCommand {
    EditCommand::SetLayerVisible { id, visible: false }
}

#[test]
fn batch_applies_in_order_and_inverse_runs_backwards() {
    let before = document_with_layers(1);
    let mut document = before.clone();
    let add = EditCommand::AddLayer {
        layer: layer(2),
        index: 1,
    };
    let batch = EditCommand::Batch(vec![add, hide(layer_id(2))]);
    let inverse = batch.apply(&mut document).unwrap();
    assert!(!document.layers()[1].visible());
    let expected = EditCommand::Batch(vec![
        EditCommand::SetLayerVisible {
            id: layer_id(2),
            visible: true,
        },
        EditCommand::RemoveLayer { id: layer_id(2) },
    ]);
    assert_eq!(inverse, expected);
    inverse.apply(&mut document).unwrap();
    assert_eq!(document, before);
}

#[test]
fn batch_with_invalid_second_command_refuses_and_leaves_document_as_before() {
    let before = document_with_layers(2);
    let mut document = before.clone();
    let batch = EditCommand::Batch(vec![
        hide(LayerId::FIRST),
        EditCommand::RemoveLayer { id: layer_id(99) },
        hide(layer_id(2)),
    ]);
    let refused = batch.apply(&mut document).unwrap_err();
    assert_eq!(refused, CommandError::LayerNotFound { id: layer_id(99) });
    assert_eq!(document, before);
}

#[test]
fn empty_batch_changes_nothing_and_inverts_to_empty_batch() {
    let mut document = document_with_layers(1);
    let inverse = EditCommand::Batch(Vec::new()).apply(&mut document).unwrap();
    assert_eq!(inverse, EditCommand::Batch(Vec::new()));
    assert_eq!(document, document_with_layers(1));
}
