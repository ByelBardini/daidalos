use uuid::Uuid;

use super::super::fixtures::{document_with_layers, layer_id};
use crate::commands::{CommandError, EditCommand};
use crate::document::{
    AreaFill, Color, Layer, LayerId, LayerName, MapDocument, ObjectAssetId, ObjectId, ObjectRef,
    ObjectScale, ObjectSize, Paint, PlacedObject, Rotation, ShapeId,
};
use crate::geometry::{ShapeGeometry, WorldPoint};

const OBJECTS: LayerId = LayerId::THIRD;

fn object_id(n: u128) -> ObjectId {
    ObjectId::from_uuid(Uuid::from_u128(n))
}

fn object(n: u128) -> PlacedObject {
    PlacedObject {
        id: object_id(n),
        asset: ObjectRef::Builtin {
            id: ObjectAssetId::new("mesa").unwrap(),
        },
        position: WorldPoint::new(1.0, 1.0).unwrap(),
        size: ObjectSize::new(2.0, 1.0).unwrap(),
        rotation: Rotation::default(),
        scale: ObjectScale::DEFAULT,
        flip_x: false,
        flip_y: false,
        light: None,
        blocks_light: false,
        tint: None,
        group: None,
    }
}

fn moved(n: u128) -> PlacedObject {
    PlacedObject {
        position: WorldPoint::new(5.0, 6.0).unwrap(),
        rotation: Rotation::new(90.0).unwrap(),
        ..object(n)
    }
}

fn objects_layer(id: LayerId, ids: &[u128]) -> Layer {
    let mut layer = Layer::objects_layer(id, LayerName::new("Objetos").unwrap());
    let objects = layer.objects_mut().unwrap();
    objects.extend(ids.iter().map(|&n| object(n)));
    layer
}

/// Chão (id 1) embaixo e a camada de Objetos com os objetos `ids`.
fn document_with_objects(ids: &[u128]) -> MapDocument {
    let mut document = document_with_layers(1);
    document.layers_mut().push(objects_layer(OBJECTS, ids));
    document
}

fn add(layer: LayerId, ids: &[u128]) -> EditCommand {
    let objects = ids.iter().map(|&n| object(n)).collect();
    EditCommand::AddObjects { layer, objects }
}

fn remove(layer: LayerId, ids: &[u128]) -> EditCommand {
    let ids = ids.iter().map(|&n| object_id(n)).collect();
    EditCommand::RemoveObjects { layer, ids }
}

fn restore(layer: LayerId, entries: &[(usize, u128)]) -> EditCommand {
    let objects = entries.iter().map(|&(i, n)| (i, object(n))).collect();
    EditCommand::RestoreObjects { layer, objects }
}

/// Os quatro comandos de objeto, todos válidos num documento com o objeto 1.
fn four_commands(layer: LayerId) -> [EditCommand; 4] {
    let replace = EditCommand::ReplaceObjects {
        layer,
        objects: vec![moved(1)],
    };
    [
        add(layer, &[2]),
        remove(layer, &[1]),
        restore(layer, &[(0, 2)]),
        replace,
    ]
}

fn ids(document: &MapDocument) -> Vec<ObjectId> {
    let layer = document.layer(OBJECTS).unwrap();
    layer.objects().iter().map(|object| object.id).collect()
}

fn assert_refused(mut document: MapDocument, command: EditCommand, expected: CommandError) {
    let before = document.clone();
    assert_eq!(command.apply(&mut document), Err(expected));
    assert_eq!(document, before);
}

#[test]
fn adding_three_objects_puts_them_on_top_and_inverse_removes_them() {
    let before = document_with_objects(&[1]);
    let mut document = before.clone();
    let inverse = add(OBJECTS, &[2, 3, 4]).apply(&mut document).unwrap();
    assert_eq!(ids(&document), [1, 2, 3, 4].map(object_id));
    assert_eq!(document.layers()[0], before.layers()[0]);
    assert_eq!(inverse, remove(OBJECTS, &[2, 3, 4]));
    inverse.apply(&mut document).unwrap();
    assert_eq!(document, before);
}

#[test]
fn removing_the_middle_object_and_undoing_keeps_the_order() {
    let before = document_with_objects(&[1, 2, 3]);
    let mut document = before.clone();
    let inverse = remove(OBJECTS, &[2]).apply(&mut document).unwrap();
    assert_eq!(ids(&document), [1, 3].map(object_id));
    assert_eq!(inverse, restore(OBJECTS, &[(1, 2)]));
    inverse.apply(&mut document).unwrap();
    assert_eq!(document, before);
}

#[test]
fn removing_out_of_order_with_a_repeated_id_restores_each_in_its_place() {
    let before = document_with_objects(&[1, 2, 3]);
    let mut document = before.clone();
    let inverse = remove(OBJECTS, &[3, 1, 3]).apply(&mut document).unwrap();
    assert_eq!(inverse, restore(OBJECTS, &[(0, 1), (2, 3)]));
    inverse.apply(&mut document).unwrap();
    assert_eq!(document, before);
}

#[test]
fn replacing_position_and_rotation_keeps_the_order_and_inverse_is_exact() {
    let before = document_with_objects(&[1, 2, 3]);
    let mut document = before.clone();
    let command = EditCommand::ReplaceObjects {
        layer: OBJECTS,
        objects: vec![moved(3), moved(1)],
    };
    let inverse = command.clone().apply(&mut document).unwrap();
    assert_eq!(ids(&document), [1, 2, 3].map(object_id));
    let objects = document.layer(OBJECTS).unwrap().objects();
    assert_eq!(objects, [moved(1), object(2), moved(3)]);
    let redo = inverse.apply(&mut document).unwrap();
    assert_eq!(document, before);
    assert_eq!(redo, command);
}

#[test]
fn object_commands_on_a_floor_layer_are_refused_expecting_objects() {
    for command in four_commands(LayerId::FIRST) {
        let expected = CommandError::WrongLayerKind {
            id: LayerId::FIRST,
            expected: "objects",
        };
        assert_refused(document_with_objects(&[1]), command, expected);
    }
}

#[test]
fn object_commands_on_a_locked_layer_are_refused() {
    let mut document = document_with_objects(&[1]);
    let lock = EditCommand::SetLayerLocked {
        id: OBJECTS,
        locked: true,
    };
    lock.apply(&mut document).unwrap();
    for command in four_commands(OBJECTS) {
        let expected = CommandError::LayerLocked { id: OBJECTS };
        assert_refused(document.clone(), command, expected);
    }
}

#[test]
fn removing_or_replacing_a_missing_object_is_refused_with_object_not_found() {
    let replace = EditCommand::ReplaceObjects {
        layer: OBJECTS,
        objects: vec![moved(1), moved(9)],
    };
    for command in [remove(OBJECTS, &[1, 9]), replace] {
        let expected = CommandError::ObjectNotFound { id: object_id(9) };
        assert_refused(document_with_objects(&[1]), command, expected);
    }
}

#[test]
fn repeated_ids_in_the_list_or_in_the_document_are_refused() {
    let twice = EditCommand::ReplaceObjects {
        layer: OBJECTS,
        objects: vec![moved(1), moved(1)],
    };
    let cases = [
        (add(OBJECTS, &[2, 2]), 2),
        (add(OBJECTS, &[2, 1]), 1),
        (restore(OBJECTS, &[(0, 2), (1, 2)]), 2),
        (restore(OBJECTS, &[(0, 1)]), 1),
        (twice, 1),
    ];
    for (command, n) in cases {
        let id = Uuid::from_u128(n);
        let expected = CommandError::DuplicateId { id };
        assert_refused(document_with_objects(&[1]), command, expected);
    }
}

#[test]
fn adding_an_id_used_in_another_objects_layer_is_refused() {
    let mut document = document_with_objects(&[1]);
    let other = layer_id(7);
    document.layers_mut().push(objects_layer(other, &[]));
    let id = Uuid::from_u128(1);
    assert_refused(document, add(other, &[1]), CommandError::DuplicateId { id });
}

#[test]
fn restoring_past_the_end_is_refused_with_index_out_of_range() {
    let command = restore(OBJECTS, &[(1, 2), (3, 3)]);
    let expected = CommandError::IndexOutOfRange { index: 3, len: 2 };
    assert_refused(document_with_objects(&[1]), command, expected);
}

#[test]
fn add_layer_bringing_an_object_id_already_used_or_repeated_is_refused() {
    for (incoming, repeated) in [(&[1][..], 1), (&[5, 5][..], 5)] {
        let command = EditCommand::AddLayer {
            layer: objects_layer(layer_id(7), incoming),
            index: 0,
        };
        let id = Uuid::from_u128(repeated);
        let expected = CommandError::DuplicateId { id };
        assert_refused(document_with_objects(&[1]), command, expected);
    }
}

#[test]
fn removing_the_objects_layer_and_undoing_brings_the_objects_back() {
    let before = document_with_objects(&[1, 2]);
    let mut document = before.clone();
    let remove_layer = EditCommand::RemoveLayer { id: OBJECTS };
    let inverse = remove_layer.apply(&mut document).unwrap();
    inverse.apply(&mut document).unwrap();
    assert_eq!(document, before);
}

/// Os comandos de forma que, sem a recusa, passariam em silêncio.
fn shape_commands(layer: LayerId) -> [EditCommand; 3] {
    let id = ShapeId::from_uuid(Uuid::from_u128(40));
    let center = WorldPoint::new(0.0, 0.0).unwrap();
    let circle = ShapeGeometry::ellipse(center, 1.0, 1.0).unwrap();
    let paint = Some(Paint::Solid(Color::rgb(0, 0, 0)));
    let shape = AreaFill::new(id, circle, paint, None);
    let ids = vec![id];
    let shapes = vec![(0, shape.clone())];
    [
        EditCommand::AddShape { layer, shape },
        EditCommand::RemoveShapes { layer, ids },
        EditCommand::RestoreShapes { layer, shapes },
    ]
}

#[test]
fn shape_commands_on_an_objects_layer_are_refused_expecting_floor() {
    for command in shape_commands(OBJECTS) {
        let expected = CommandError::WrongLayerKind {
            id: OBJECTS,
            expected: "floor",
        };
        assert_refused(document_with_objects(&[1]), command, expected);
    }
}

fn arrange(order: &[(usize, u128)]) -> EditCommand {
    let order = order.iter().map(|&(at, n)| (at, object_id(n))).collect();
    EditCommand::ArrangeObjects {
        layer: OBJECTS,
        order,
    }
}

fn drawn(document: &MapDocument) -> Vec<ObjectId> {
    let objects = document.layers().iter().flat_map(Layer::objects);
    objects.map(|object| object.id).collect()
}

#[test]
fn arranging_moves_to_the_asked_positions_and_undoes_exactly() {
    let mut document = document_with_objects(&[1, 2, 3, 4]);
    let before = document.clone();
    let inverse = arrange(&[(3, 2), (2, 1)]).apply(&mut document).unwrap();
    assert_eq!(drawn(&document), [3, 4, 1, 2].map(object_id));
    inverse.apply(&mut document).unwrap();
    assert_eq!(document, before);
}

#[test]
fn arranging_refuses_bad_positions_and_ids_leaving_the_document() {
    let mut document = document_with_objects(&[1, 2]);
    let before = document.clone();
    for order in [
        &[(2, 1)][..],
        &[(0, 1), (0, 2)],
        &[(0, 9)],
        &[(0, 1), (1, 1)],
    ] {
        assert!(arrange(order).apply(&mut document).is_err(), "{order:?}");
        assert_eq!(document, before, "{order:?}");
    }
}

#[test]
fn object_commands_on_a_lighting_layer_are_refused_expecting_objects() {
    let mut document = document_with_objects(&[1]);
    let id = LayerId::from_uuid(Uuid::from_u128(9));
    let name = LayerName::new("Luzes").unwrap();
    document.layers_mut().push(Layer::lighting_layer(id, name));
    for command in four_commands(id) {
        let expected = CommandError::WrongLayerKind {
            id,
            expected: "objects",
        };
        assert_refused(document.clone(), command, expected);
    }
}
