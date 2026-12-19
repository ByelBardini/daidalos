use uuid::Uuid;

use super::super::fixtures::{document_with_layers, layer_id, with_shapes};
use crate::commands::{CommandError, EditCommand, History};
use crate::document::{
    AreaFill, BrushPath, BrushWidth, Color, DocumentName, LayerId, MapDocument, Paint, Rotation,
    ShapeId, ShapeStroke, Softness, StrokeWidth, TextureId, TextureOffset, TextureRef,
    TextureScale,
};
use crate::geometry::{ShapeGeometry, WorldPoint, WorldRect};

mod arrange;

fn solid(red: u8, green: u8, blue: u8) -> Paint {
    Paint::Solid(Color::rgb(red, green, blue))
}

fn stone() -> Paint {
    Paint::Texture {
        texture: TextureRef::Builtin {
            id: TextureId::new("pedra-lisa").unwrap(),
        },
        scale: TextureScale::DEFAULT,
        fallback: Color::rgb(0x8a, 0x82, 0x73),
        rotation: Rotation::default(),
        offset: TextureOffset::default(),
    }
}

fn shape_id(n: u128) -> ShapeId {
    ShapeId::from_uuid(Uuid::from_u128(n))
}

fn square_at(x: f32) -> ShapeGeometry {
    let min = WorldPoint::new(x, 0.0).unwrap();
    let max = WorldPoint::new(x + 2.0, 2.0).unwrap();
    ShapeGeometry::rect(WorldRect::from_corners(min, max)).unwrap()
}

fn square(n: u128) -> AreaFill {
    AreaFill::new(shape_id(n), square_at(0.0), Some(solid(10, 20, 30)), None)
}

fn reshaped(n: u128, geometry: ShapeGeometry) -> AreaFill {
    AreaFill::new(shape_id(n), geometry, Some(solid(10, 20, 30)), None)
}

/// A camada "Chão" com as formas `ids` (círculos pretos sem contorno).
fn floor_with(ids: &[u128]) -> MapDocument {
    let mut document = document_with_layers(1);
    let floor = document.layers_mut().remove(0);
    document.layers_mut().push(with_shapes(floor, ids));
    document
}

fn floor_ids(document: &MapDocument) -> Vec<ShapeId> {
    document.layers()[0]
        .shapes()
        .iter()
        .map(AreaFill::id)
        .collect()
}

fn locked(mut document: MapDocument) -> MapDocument {
    document.layers_mut()[0].set_locked(true);
    document
}

fn apply_and_undo(before: &MapDocument, command: EditCommand) -> MapDocument {
    let mut document = before.clone();
    let inverse = command.apply(&mut document).unwrap();
    let after = document.clone();
    inverse.apply(&mut document).unwrap();
    assert_eq!(&document, before);
    after
}

#[test]
fn add_shape_puts_it_on_top_and_inverse_restores_the_document() {
    let before = floor_with(&[1]);
    let add = EditCommand::AddShape {
        layer: LayerId::FIRST,
        shape: square(2),
    };
    let after = apply_and_undo(&before, add);
    assert_eq!(floor_ids(&after), vec![shape_id(1), shape_id(2)]);
    assert_eq!(after.layers()[0].shapes()[1], square(2));
}

#[test]
fn remove_first_and_third_keeps_the_middle_and_inverse_puts_them_back_at_0_and_2() {
    let before = floor_with(&[1, 2, 3]);
    let mut document = before.clone();
    let remove = EditCommand::RemoveShapes {
        layer: LayerId::FIRST,
        ids: vec![shape_id(3), shape_id(1)],
    };
    let inverse = remove.apply(&mut document).unwrap();
    assert_eq!(floor_ids(&document), vec![shape_id(2)]);
    let restored_indices: Vec<usize> = match &inverse {
        EditCommand::RestoreShapes { shapes, .. } => shapes.iter().map(|(at, _)| *at).collect(),
        _ => Vec::new(),
    };
    assert_eq!(restored_indices, vec![0, 2]);
    inverse.apply(&mut document).unwrap();
    assert_eq!(document, before);
}

/// O quadrado de 2×2 na origem esticado para 5×2.
fn stretched_square() -> ShapeGeometry {
    let original = square_at(0.0);
    let origin = WorldPoint::new(0.0, 0.0).unwrap();
    let wider = WorldRect::from_corners(origin, WorldPoint::new(5.0, 2.0).unwrap());
    original.fitted(original.bounds(), wider).unwrap()
}

#[test]
fn replace_shapes_of_a_moved_and_a_resized_shape_and_inverse_restores_both() {
    let mut before = floor_with(&[]);
    let shapes = before.layers_mut()[0].shapes_mut();
    shapes.extend([square(1), square(2)]);
    let moved = square_at(0.0).translated(3.0, -1.0).unwrap();
    let resized = stretched_square();
    let replace = EditCommand::ReplaceShapes {
        layer: LayerId::FIRST,
        shapes: vec![reshaped(1, moved.clone()), reshaped(2, resized.clone())],
    };
    let after = apply_and_undo(&before, replace);
    let shapes = after.layers()[0].shapes();
    let geometries = (shapes[0].geometry().shape(), shapes[1].geometry().shape());
    assert_eq!(geometries, (Some(&moved), Some(&resized)));
    assert_eq!(shapes[0].fill(), square(1).fill());
}

fn outline(paint: Paint) -> ShapeStroke {
    ShapeStroke {
        paint,
        width: StrokeWidth::DEFAULT,
    }
}

#[test]
fn set_style_on_two_differently_styled_shapes_and_inverse_restores_each_style() {
    let mut before = floor_with(&[1]);
    let red = Some(outline(solid(200, 0, 0)));
    let outlined = AreaFill::new(shape_id(2), square_at(4.0), Some(solid(1, 2, 3)), red);
    before.layers_mut()[0].shapes_mut().push(outlined);
    let slate = Paint::Solid(Color::from_hex("#4f6f7a").unwrap());
    let restyle = EditCommand::SetShapeStyle {
        layer: LayerId::FIRST,
        ids: vec![shape_id(1), shape_id(2)],
        fill: Some(Some(slate.clone())),
        stroke: Some(None),
    };
    let after = apply_and_undo(&before, restyle);
    for shape in after.layers()[0].shapes() {
        assert_eq!((shape.fill(), shape.stroke()), (Some(&slate), None));
    }
}

#[test]
fn set_style_with_none_keeps_the_untouched_part() {
    let mut document = floor_with(&[1]);
    let keep_fill = EditCommand::SetShapeStyle {
        layer: LayerId::FIRST,
        ids: vec![shape_id(1)],
        fill: None,
        stroke: Some(Some(outline(solid(9, 9, 9)))),
    };
    keep_fill.apply(&mut document).unwrap();
    let shape = &document.layers()[0].shapes()[0];
    assert_eq!(shape.fill(), Some(&solid(0, 0, 0)));
    assert!(shape.stroke().is_some());
}

#[test]
fn set_style_can_turn_the_fill_off_and_undo_turns_it_back_on() {
    let before = floor_with(&[1]);
    let outline_only = EditCommand::SetShapeStyle {
        layer: LayerId::FIRST,
        ids: vec![shape_id(1)],
        fill: Some(None),
        stroke: None,
    };
    let mut document = before.clone();
    let inverse = outline_only.apply(&mut document).unwrap();
    assert_eq!(document.layers()[0].shapes()[0].fill(), None);
    inverse.apply(&mut document).unwrap();
    assert_eq!(document, before);
}

/// Um comando de cada variante de forma, todos válidos em `floor_with(&[1])`.
fn every_shape_command(layer: LayerId) -> Vec<EditCommand> {
    let mut commands = vec![
        EditCommand::AddShape {
            layer,
            shape: square(9),
        },
        EditCommand::RemoveShapes {
            layer,
            ids: vec![shape_id(1)],
        },
        EditCommand::RestoreShapes {
            layer,
            shapes: vec![(0, square(9))],
        },
    ];
    commands.extend(edit_commands(layer));
    commands
}

fn edit_commands(layer: LayerId) -> [EditCommand; 3] {
    let white = solid(255, 255, 255);
    [
        EditCommand::ReplaceShapes {
            layer,
            shapes: vec![reshaped(1, square_at(5.0))],
        },
        EditCommand::SetShapeStyle {
            layer,
            ids: vec![shape_id(1)],
            fill: Some(Some(white.clone())),
            stroke: None,
        },
        EditCommand::RestoreStyles {
            layer,
            styles: vec![(shape_id(1), Some(white), None)],
        },
    ]
}

#[test]
fn every_shape_command_is_valid_on_an_unlocked_layer() {
    let before = floor_with(&[1]);
    for command in every_shape_command(LayerId::FIRST) {
        assert!(
            command.clone().apply(&mut before.clone()).is_ok(),
            "{command:?}"
        );
    }
}

#[test]
fn every_shape_command_refuses_a_locked_layer_and_leaves_the_document() {
    let before = locked(floor_with(&[1]));
    for command in every_shape_command(LayerId::FIRST) {
        let mut document = before.clone();
        let refused = command.clone().apply(&mut document);
        let expected = CommandError::LayerLocked { id: LayerId::FIRST };
        assert_eq!(refused, Err(expected), "{command:?}");
        assert_eq!(document, before, "{command:?}");
    }
}

#[test]
fn every_shape_command_refuses_a_missing_layer() {
    let before = floor_with(&[1]);
    for command in every_shape_command(layer_id(99)) {
        let refused = command.clone().apply(&mut before.clone());
        let expected = CommandError::LayerNotFound { id: layer_id(99) };
        assert_eq!(refused, Err(expected), "{command:?}");
    }
}

#[test]
fn shape_of_another_layer_is_not_found_and_nothing_changes() {
    let mut before = document_with_layers(2);
    let upper = before.layers_mut().remove(1);
    before.layers_mut().push(with_shapes(upper, &[7]));
    before.layers_mut()[0].shapes_mut().push(square(1));
    let mut document = before.clone();
    let remove = EditCommand::RemoveShapes {
        layer: LayerId::FIRST,
        ids: vec![shape_id(1), shape_id(7)],
    };
    let refused = remove.apply(&mut document);
    assert_eq!(
        refused,
        Err(CommandError::ShapeNotFound { id: shape_id(7) })
    );
    assert_eq!(document, before);
}

#[test]
fn replace_shapes_with_one_unknown_id_changes_nothing() {
    let before = floor_with(&[1]);
    let mut document = before.clone();
    let replace = EditCommand::ReplaceShapes {
        layer: LayerId::FIRST,
        shapes: vec![reshaped(1, square_at(5.0)), reshaped(8, square_at(1.0))],
    };
    let refused = replace.apply(&mut document);
    assert_eq!(
        refused,
        Err(CommandError::ShapeNotFound { id: shape_id(8) })
    );
    assert_eq!(document, before);
}

#[test]
fn add_shape_with_an_id_used_in_another_layer_is_a_duplicate() {
    let mut before = document_with_layers(2);
    let upper = before.layers_mut().remove(1);
    before.layers_mut().push(with_shapes(upper, &[7]));
    let mut document = before.clone();
    let add = EditCommand::AddShape {
        layer: LayerId::FIRST,
        shape: square(7),
    };
    let refused = add.apply(&mut document);
    let expected = CommandError::DuplicateId {
        id: shape_id(7).as_uuid(),
    };
    assert_eq!(refused, Err(expected));
    assert_eq!(document, before);
}

#[test]
fn restore_shapes_refuses_an_index_past_the_end() {
    let before = floor_with(&[1]);
    let mut document = before.clone();
    let restore = EditCommand::RestoreShapes {
        layer: LayerId::FIRST,
        shapes: vec![(0, square(2)), (3, square(3))],
    };
    let refused = restore.apply(&mut document);
    assert_eq!(
        refused,
        Err(CommandError::IndexOutOfRange { index: 3, len: 2 })
    );
    assert_eq!(document, before);
}

#[test]
fn batch_of_replace_shapes_and_set_style_is_undone_in_one_step() {
    let before = floor_with(&[1]);
    let mut document = before.clone();
    let mut history = History::default();
    let batch = EditCommand::Batch(vec![
        EditCommand::ReplaceShapes {
            layer: LayerId::FIRST,
            shapes: vec![reshaped(1, square_at(5.0))],
        },
        EditCommand::SetShapeStyle {
            layer: LayerId::FIRST,
            ids: vec![shape_id(1)],
            fill: Some(Some(solid(79, 111, 122))),
            stroke: None,
        },
    ]);
    history.execute(&mut document, batch).unwrap();
    assert_ne!(document, before);
    assert!(history.undo(&mut document).unwrap());
    assert_eq!(document, before);
    assert!(!history.can_undo());
}

#[test]
fn set_fill_texture_on_two_shapes_and_inverse_restores_each_style() {
    let mut before = floor_with(&[1]);
    let outlined = AreaFill::new(
        shape_id(2),
        square_at(4.0),
        Some(solid(1, 2, 3)),
        Some(outline(solid(200, 0, 0))),
    );
    before.layers_mut()[0].shapes_mut().push(outlined);
    let restyle = EditCommand::SetShapeStyle {
        layer: LayerId::FIRST,
        ids: vec![shape_id(1), shape_id(2)],
        fill: Some(Some(stone())),
        stroke: None,
    };
    let after = apply_and_undo(&before, restyle);
    for shape in after.layers()[0].shapes() {
        assert_eq!(shape.fill(), Some(&stone()));
    }
    assert!(after.layers()[0].shapes()[1].stroke().is_some());
}

fn set_stroke(document: &mut MapDocument, stroke: &ShapeStroke) {
    let command = EditCommand::SetShapeStyle {
        layer: LayerId::FIRST,
        ids: vec![shape_id(1)],
        fill: None,
        stroke: Some(Some(stroke.clone())),
    };
    command.apply(document).unwrap();
}

#[test]
fn set_stroke_texture_keeps_the_width() {
    let mut document = floor_with(&[1]);
    let wide = ShapeStroke {
        paint: solid(9, 9, 9),
        width: StrokeWidth::new(0.5).unwrap(),
    };
    set_stroke(&mut document, &wide);
    let textured = ShapeStroke {
        paint: stone(),
        ..wide
    };
    set_stroke(&mut document, &textured);
    assert_eq!(document.layers()[0].shapes()[0].stroke(), Some(&textured));
}

#[test]
fn set_style_with_an_unknown_id_in_a_batch_undoes_the_first_command() {
    let before = floor_with(&[1]);
    let mut document = before.clone();
    let style = |id| EditCommand::SetShapeStyle {
        layer: LayerId::FIRST,
        ids: vec![shape_id(id)],
        fill: Some(Some(stone())),
        stroke: None,
    };
    let refused = EditCommand::Batch(vec![style(1), style(8)]).apply(&mut document);
    assert_eq!(
        refused,
        Err(CommandError::ShapeNotFound { id: shape_id(8) })
    );
    assert_eq!(document, before);
}

fn dab(x: f32, y: f32) -> BrushPath {
    let at = vec![WorldPoint::new(x, y).unwrap()];
    BrushPath::new(at, BrushWidth::new(0.5).unwrap(), Softness::DEFAULT).unwrap()
}

/// Dois itens no Chão, o de baixo já com um recorte.
fn floor_with_an_erased_shape() -> MapDocument {
    let mut document = floor_with(&[]);
    let shapes = document.layers_mut()[0].shapes_mut();
    shapes.extend([square(1).erased(dab(1.0, 1.0)), square(2)]);
    document
}

#[test]
fn replace_shapes_keeps_the_order_and_undo_brings_back_the_erasures() {
    let before = floor_with_an_erased_shape();
    let erased_twice = before.layers()[0].shapes()[0].erased(dab(0.5, 0.5));
    let replace = EditCommand::ReplaceShapes {
        layer: LayerId::FIRST,
        shapes: vec![
            square(2).erased(dab(2.0, 2.0)),
            reshaped(1, square_at(3.0)),
            erased_twice.clone(),
        ],
    };
    let after = apply_and_undo(&before, replace);
    assert_eq!(floor_ids(&after), vec![shape_id(1), shape_id(2)]);
    assert_eq!(after.layers()[0].shapes()[0], erased_twice);
    assert_eq!(after.layers()[0].shapes()[1].erasures(), [dab(2.0, 2.0)]);
}

#[test]
fn set_style_on_an_erased_shape_keeps_the_erasure() {
    let before = floor_with_an_erased_shape();
    let restyle = EditCommand::SetShapeStyle {
        layer: LayerId::FIRST,
        ids: vec![shape_id(1)],
        fill: Some(Some(stone())),
        stroke: None,
    };
    let after = apply_and_undo(&before, restyle);
    let shape = &after.layers()[0].shapes()[0];
    assert_eq!(shape.fill(), Some(&stone()));
    assert_eq!(shape.erasures(), [dab(1.0, 1.0)]);
}

#[test]
fn replace_shapes_on_a_walls_layer_is_the_wrong_layer_kind() {
    let before = MapDocument::new(DocumentName::new("Cripta").unwrap());
    let mut document = before.clone();
    let replace = EditCommand::ReplaceShapes {
        layer: LayerId::SECOND,
        shapes: vec![square(1)],
    };
    let refused = replace.apply(&mut document);
    let expected = CommandError::WrongLayerKind {
        id: LayerId::SECOND,
        expected: "floor",
    };
    assert_eq!(refused, Err(expected));
    assert_eq!(document, before);
}
