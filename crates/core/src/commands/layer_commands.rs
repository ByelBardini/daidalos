//! As operações de camada. Cada uma devolve o seu inverso; a camada travada
//! aceita todas (senão não destrava): a trava só recusa edição de forma.

use super::lighting_commands::check_new;
use super::object_commands::check_new_objects;
use super::{CommandError, EditCommand};
use crate::document::{Layer, LayerId, LayerName, MapDocument, Opacity, ShapeId};

pub(super) fn add_layer(
    document: &mut MapDocument,
    layer: Layer,
    index: usize,
) -> Result<EditCommand, CommandError> {
    let len = document.layers().len();
    if index > len {
        return Err(CommandError::IndexOutOfRange { index, len });
    }
    check_new_ids(document, &layer)?;
    let id = layer.id();
    document.layers_mut().insert(index, layer);
    Ok(EditCommand::RemoveLayer { id })
}

pub(super) fn remove_layer(
    document: &mut MapDocument,
    id: LayerId,
) -> Result<EditCommand, CommandError> {
    let index = layer_index(document, id)?;
    let layer = document.layers_mut().remove(index);
    Ok(EditCommand::AddLayer { layer, index })
}

pub(super) fn move_layer(
    document: &mut MapDocument,
    id: LayerId,
    to_index: usize,
) -> Result<EditCommand, CommandError> {
    let from_index = layer_index(document, id)?;
    let len_without = document.layers().len() - 1;
    if to_index > len_without {
        return Err(CommandError::IndexOutOfRange {
            index: to_index,
            len: len_without,
        });
    }
    let layer = document.layers_mut().remove(from_index);
    document.layers_mut().insert(to_index, layer);
    Ok(EditCommand::MoveLayer {
        id,
        to_index: from_index,
    })
}

pub(super) fn rename_layer(
    document: &mut MapDocument,
    id: LayerId,
    name: LayerName,
) -> Result<EditCommand, CommandError> {
    let layer = existing_layer_mut(document, id)?;
    let previous = layer.name().clone();
    layer.set_name(name);
    Ok(EditCommand::RenameLayer { id, name: previous })
}

pub(super) fn set_layer_visible(
    document: &mut MapDocument,
    id: LayerId,
    visible: bool,
) -> Result<EditCommand, CommandError> {
    let layer = existing_layer_mut(document, id)?;
    let previous = layer.visible();
    layer.set_visible(visible);
    Ok(EditCommand::SetLayerVisible {
        id,
        visible: previous,
    })
}

pub(super) fn set_layer_locked(
    document: &mut MapDocument,
    id: LayerId,
    locked: bool,
) -> Result<EditCommand, CommandError> {
    let layer = existing_layer_mut(document, id)?;
    let previous = layer.locked();
    layer.set_locked(locked);
    Ok(EditCommand::SetLayerLocked {
        id,
        locked: previous,
    })
}

pub(super) fn set_layer_opacity(
    document: &mut MapDocument,
    id: LayerId,
    opacity: Opacity,
) -> Result<EditCommand, CommandError> {
    let layer = existing_layer_mut(document, id)?;
    let previous = layer.opacity();
    layer.set_opacity(opacity);
    Ok(EditCommand::SetLayerOpacity {
        id,
        opacity: previous,
    })
}

/// A camada pelo id, ou `LayerNotFound` citando o id.
pub(super) fn existing_layer_mut(
    document: &mut MapDocument,
    id: LayerId,
) -> Result<&mut Layer, CommandError> {
    document
        .layer_mut(id)
        .ok_or(CommandError::LayerNotFound { id })
}

/// Se alguma camada do documento já tem uma forma com este id.
pub(super) fn document_has_shape(document: &MapDocument, id: ShapeId) -> bool {
    document
        .layers()
        .iter()
        .flat_map(Layer::shapes)
        .any(|shape| shape.id() == id)
}

fn layer_index(document: &MapDocument, id: LayerId) -> Result<usize, CommandError> {
    document
        .layers()
        .iter()
        .position(|layer| layer.id() == id)
        .ok_or(CommandError::LayerNotFound { id })
}

/// O documento não abre com id repetido (`MapDocumentError`), então a camada
/// que entra não pode trazer id de camada, forma, objeto, luz, área ou nota que já exista.
fn check_new_ids(document: &MapDocument, layer: &Layer) -> Result<(), CommandError> {
    if document.layer(layer.id()).is_some() {
        return Err(CommandError::DuplicateId {
            id: layer.id().as_uuid(),
        });
    }
    let taken = layer
        .shapes()
        .iter()
        .find(|shape| document_has_shape(document, shape.id()));
    if let Some(shape) = taken {
        return Err(CommandError::DuplicateId {
            id: shape.id().as_uuid(),
        });
    }
    check_new_lighting(document, layer)?;
    check_new(document, layer.notes())?;
    check_new_objects(document, layer.objects())
}

fn check_new_lighting(document: &MapDocument, layer: &Layer) -> Result<(), CommandError> {
    let layers = document.layers();
    let lights: Vec<_> = layers.iter().flat_map(Layer::lights).collect();
    let areas: Vec<_> = layers.iter().flat_map(Layer::areas).collect();
    let light = layer
        .lights()
        .iter()
        .find(|new| lights.iter().any(|light| light.id == new.id))
        .map(|new| new.id.as_uuid());
    let area = layer
        .areas()
        .iter()
        .find(|new| areas.iter().any(|area| area.id == new.id))
        .map(|new| new.id.as_uuid());
    light
        .or(area)
        .map_or(Ok(()), |id| Err(CommandError::DuplicateId { id }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::fixtures::{document_with_layers, layer, layer_id, lighting, with_shapes};
    use crate::document::{
        AreaEffect, AreaId, Color, LightArea, LightId, LightSource, Note, NoteIcon, NoteId,
        NoteText, PointLight,
    };
    use crate::geometry::{ShapeGeometry, WorldPoint};
    use uuid::Uuid;

    fn order(document: &MapDocument) -> Vec<LayerId> {
        document.layers().iter().map(Layer::id).collect()
    }

    #[test]
    fn add_layer_at_index_1_goes_on_top_and_inverse_restores() {
        let before = document_with_layers(1);
        let mut document = before.clone();
        let inverse = EditCommand::AddLayer {
            layer: layer(2),
            index: 1,
        }
        .apply(&mut document)
        .unwrap();
        assert_eq!(order(&document), [LayerId::FIRST, layer_id(2)]);
        assert_eq!(inverse, EditCommand::RemoveLayer { id: layer_id(2) });
        inverse.apply(&mut document).unwrap();
        assert_eq!(document, before);
    }

    #[test]
    fn remove_layer_inverse_brings_it_back_at_same_index_with_shapes() {
        let mut document = document_with_layers(3);
        let filled = with_shapes(layer(2), &[21, 22]);
        *document.layer_mut(layer_id(2)).unwrap() = filled.clone();
        let before = document.clone();
        let inverse = EditCommand::RemoveLayer { id: layer_id(2) }
            .apply(&mut document)
            .unwrap();
        assert_eq!(order(&document), [LayerId::FIRST, layer_id(3)]);
        let expected = EditCommand::AddLayer {
            layer: filled,
            index: 1,
        };
        assert_eq!(inverse, expected);
        inverse.apply(&mut document).unwrap();
        assert_eq!(document, before);
    }

    #[test]
    fn move_bottom_layer_to_index_2_reorders_and_inverse_returns() {
        let before = document_with_layers(3);
        let mut document = before.clone();
        let inverse = EditCommand::MoveLayer {
            id: LayerId::FIRST,
            to_index: 2,
        }
        .apply(&mut document)
        .unwrap();
        assert_eq!(order(&document), [layer_id(2), layer_id(3), LayerId::FIRST]);
        inverse.apply(&mut document).unwrap();
        assert_eq!(document, before);
    }

    #[test]
    fn move_layer_past_the_top_refuses_citing_the_list_without_it() {
        let mut document = document_with_layers(3);
        let refused = EditCommand::MoveLayer {
            id: LayerId::FIRST,
            to_index: 3,
        }
        .apply(&mut document)
        .unwrap_err();
        assert_eq!(refused, CommandError::IndexOutOfRange { index: 3, len: 2 });
        assert_eq!(document, document_with_layers(3));
    }

    fn property_commands() -> Vec<EditCommand> {
        let id = LayerId::FIRST;
        vec![
            EditCommand::RenameLayer {
                id,
                name: LayerName::new("Água").unwrap(),
            },
            EditCommand::SetLayerVisible { id, visible: false },
            EditCommand::SetLayerLocked { id, locked: true },
            EditCommand::SetLayerOpacity {
                id,
                opacity: Opacity::new(0.4).unwrap(),
            },
        ]
    }

    #[test]
    fn property_commands_change_the_field_and_inverse_is_exact() {
        for command in property_commands() {
            let before = document_with_layers(1);
            let mut document = before.clone();
            let inverse = command.clone().apply(&mut document).unwrap();
            assert_ne!(document, before, "{command:?} changed nothing");
            let redo = inverse.apply(&mut document).unwrap();
            assert_eq!(document, before, "{command:?}");
            assert_eq!(redo, command);
        }
    }

    #[test]
    fn property_commands_still_apply_on_a_locked_layer() {
        let mut locked = document_with_layers(1);
        EditCommand::SetLayerLocked {
            id: LayerId::FIRST,
            locked: true,
        }
        .apply(&mut locked)
        .unwrap();
        for command in property_commands() {
            let mut document = locked.clone();
            let inverse = command.clone().apply(&mut document).unwrap();
            inverse.apply(&mut document).unwrap();
            assert_eq!(document, locked, "{command:?}");
        }
    }

    #[test]
    fn unknown_layer_id_refuses_with_layer_not_found_citing_it() {
        let missing = layer_id(99);
        let commands = [
            EditCommand::RemoveLayer { id: missing },
            EditCommand::MoveLayer {
                id: missing,
                to_index: 0,
            },
            EditCommand::SetLayerVisible {
                id: missing,
                visible: false,
            },
        ];
        for command in commands {
            let mut document = document_with_layers(1);
            let refused = command.apply(&mut document).unwrap_err();
            assert_eq!(refused, CommandError::LayerNotFound { id: missing });
            assert!(refused.to_string().contains(&missing.to_string()));
            assert_eq!(document, document_with_layers(1));
        }
    }

    #[test]
    fn add_layer_at_index_5_of_1_refuses_out_of_range() {
        let mut document = document_with_layers(1);
        let refused = EditCommand::AddLayer {
            layer: layer(2),
            index: 5,
        }
        .apply(&mut document)
        .unwrap_err();
        assert_eq!(refused, CommandError::IndexOutOfRange { index: 5, len: 1 });
        assert_eq!(refused.to_string(), "layer index must be 0..=1, got 5");
        assert_eq!(document, document_with_layers(1));
    }

    #[test]
    fn add_layer_with_existing_layer_id_refuses_duplicate() {
        let mut document = document_with_layers(2);
        let refused = EditCommand::AddLayer {
            layer: layer(2),
            index: 0,
        }
        .apply(&mut document)
        .unwrap_err();
        let expected = CommandError::DuplicateId {
            id: layer_id(2).as_uuid(),
        };
        assert_eq!(refused, expected);
        assert_eq!(document, document_with_layers(2));
    }

    #[test]
    fn add_layer_bringing_a_shape_id_already_used_refuses_duplicate() {
        let mut document = document_with_layers(1);
        *document.layer_mut(LayerId::FIRST).unwrap() =
            with_shapes(document.layers()[0].clone(), &[7]);
        let before = document.clone();
        let refused = EditCommand::AddLayer {
            layer: with_shapes(layer(2), &[7]),
            index: 1,
        }
        .apply(&mut document)
        .unwrap_err();
        let shape = before.layers()[0].shapes()[0].id();
        assert_eq!(
            refused,
            CommandError::DuplicateId {
                id: shape.as_uuid()
            }
        );
        assert_eq!(document, before);
    }

    #[test]
    fn add_layer_bringing_a_light_or_area_id_already_used_refuses_duplicate() {
        let mut document = document_with_layers(1);
        let first = lit(2);
        EditCommand::AddLayer {
            layer: first.clone(),
            index: 1,
        }
        .apply(&mut document)
        .unwrap();
        let before = document.clone();
        for (layer, id) in repeating(&first) {
            let add = EditCommand::AddLayer { layer, index: 2 };
            assert_eq!(
                add.apply(&mut document),
                Err(CommandError::DuplicateId { id })
            );
        }
        assert_eq!(document, before);
    }

    // Regression: AddLayer aceitava nota de id já usado e o mapa salvo não
    // reabria (DuplicateNoteId) — anotações do mestre, fase 2, 2026-12-15.
    #[test]
    fn add_layer_bringing_a_note_id_already_used_or_repeated_refuses_duplicate() {
        let mut document = document_with_layers(1);
        let add = EditCommand::AddLayer {
            layer: noted(2, &[50]),
            index: 1,
        };
        add.apply(&mut document).unwrap();
        let before = document.clone();
        for (layer, repeated) in [(noted(3, &[50]), 50), (noted(3, &[51, 51]), 51)] {
            let add = EditCommand::AddLayer { layer, index: 2 };
            let id = Uuid::from_u128(repeated);
            assert_eq!(
                add.apply(&mut document),
                Err(CommandError::DuplicateId { id })
            );
            assert_eq!(document, before);
        }
    }

    /// Camada de Notas `n` com uma nota por id de `ids`.
    fn noted(n: u128, ids: &[u128]) -> Layer {
        let mut target = Layer::notes_layer(layer_id(n), LayerName::new("Notas").unwrap());
        let notes = target.notes_mut().unwrap();
        notes.extend(ids.iter().map(|&id| Note {
            id: NoteId::from_uuid(Uuid::from_u128(id)),
            position: WorldPoint::new(0.0, 0.0).unwrap(),
            text: NoteText::default(),
            icon: NoteIcon::default(),
            color: Color::rgb(0, 0, 0),
        }));
        target
    }

    /// Duas camadas novas: uma repete só a luz de `first`, a outra só a área.
    fn repeating(first: &Layer) -> [(Layer, Uuid); 2] {
        let mut same_light = lit(3);
        same_light.areas_mut().unwrap().clear();
        let mut same_area = lit(3);
        same_area.lights_mut().unwrap().clear();
        [
            (same_light, first.lights()[0].id.as_uuid()),
            (same_area, first.areas()[0].id.as_uuid()),
        ]
    }

    /// Camada de Iluminação `n` com uma luz e uma área de ids fixos.
    fn lit(n: u128) -> Layer {
        let mut target = lighting(n);
        let at = WorldPoint::new(0.0, 0.0).unwrap();
        target.lights_mut().unwrap().push(PointLight {
            id: LightId::from_uuid(Uuid::from_u128(40)),
            position: at,
            source: LightSource::DEFAULT,
        });
        target.areas_mut().unwrap().push(LightArea {
            id: AreaId::from_uuid(Uuid::from_u128(41)),
            geometry: ShapeGeometry::ellipse(at, 1.0, 1.0).unwrap(),
            effect: AreaEffect::MagicDarkness,
        });
        target
    }
}
