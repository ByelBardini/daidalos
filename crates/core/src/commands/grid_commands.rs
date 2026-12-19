//! O grid como passo do desfazer: é do mapa, não de uma camada, então não há
//! trava nem id a conferir.

use super::EditCommand;
use crate::document::{GridSettings, MapDocument};

pub(super) fn set_grid(document: &mut MapDocument, settings: GridSettings) -> EditCommand {
    let previous = document.grid();
    document.set_grid(settings);
    EditCommand::SetGrid { settings: previous }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::super::fixtures::{document_with_layers, layer_id};
    use super::super::{CommandError, History};
    use super::*;
    use crate::document::{Color, GridLineStyle, GridThickness, Opacity};

    fn changed() -> GridSettings {
        GridSettings {
            color: Color::rgb(0xc8, 0x10, 0x2e),
            opacity: Opacity::new(0.8).unwrap(),
            thickness: GridThickness::new(0.05).unwrap(),
            style: GridLineStyle::Dotted,
            visible: false,
        }
    }

    fn assert_round_trip(before: &MapDocument) {
        let mut document = before.clone();
        let inverse = EditCommand::SetGrid {
            settings: changed(),
        }
        .apply(&mut document)
        .unwrap();
        assert_eq!(document.grid(), changed());
        inverse.apply(&mut document).unwrap();
        assert_eq!(&document, before);
    }

    #[test]
    fn set_grid_swaps_every_field_and_the_inverse_restores_the_document() {
        assert_round_trip(&document_with_layers(2));
    }

    #[test]
    fn set_grid_ignores_locked_layers_and_a_map_without_layers() {
        let mut locked = document_with_layers(2);
        for layer in locked.layers_mut() {
            layer.set_locked(true);
        }
        assert_round_trip(&locked);
        let mut empty = document_with_layers(1);
        empty.layers_mut().clear();
        assert_round_trip(&empty);
    }

    #[test]
    fn set_grid_inside_a_batch_that_fails_later_is_rolled_back() {
        let before = document_with_layers(1);
        let mut document = before.clone();
        let missing = layer_id(Uuid::max().as_u128());
        let batch = EditCommand::Batch(vec![
            EditCommand::SetGrid {
                settings: changed(),
            },
            EditCommand::RemoveLayer { id: missing },
        ]);
        let refused = batch.apply(&mut document);
        assert_eq!(refused, Err(CommandError::LayerNotFound { id: missing }));
        assert_eq!(document, before);
    }

    #[test]
    fn set_grid_is_one_undo_step_and_one_redo_step_in_the_history() {
        let before = document_with_layers(1);
        let mut document = before.clone();
        let mut history = History::new(10);
        let command = EditCommand::SetGrid {
            settings: changed(),
        };
        history.execute(&mut document, command).unwrap();
        assert!(history.undo(&mut document).unwrap());
        assert_eq!(document, before);
        assert!(!history.can_undo());
        assert!(history.redo(&mut document).unwrap());
        assert_eq!(document.grid(), changed());
        assert!(!history.can_redo());
    }
}
