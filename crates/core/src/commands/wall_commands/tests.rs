use uuid::Uuid;

use super::super::fixtures::{document_with_layers, layer, layer_id, lighting, with_shapes};
use crate::commands::{CommandError, EditCommand, HISTORY_LIMIT, History};
use crate::document::{
    Color, Layer, LayerId, LayerName, MapDocument, Opening, OpeningId, OpeningKind, OpeningSprite,
    OpeningWidth, Paint, SegmentFraction, Wall, WallId, WallThickness,
};
use crate::geometry::WorldPoint;

const WALLS: LayerId = LayerId::SECOND;

mod arrange;

fn wall_id(n: u128) -> WallId {
    WallId::from_uuid(Uuid::from_u128(n))
}

fn opening(n: u128, center: f32, width: f32) -> Opening {
    Opening {
        id: OpeningId::from_uuid(Uuid::from_u128(n)),
        kind: OpeningKind::Door,
        segment: 0,
        center: SegmentFraction::new(center).unwrap(),
        width: OpeningWidth::new(width).unwrap(),
        sprite: OpeningSprite::DoorWood,
        open: false,
        flip_x: false,
        flip_y: false,
    }
}

/// Parede reta de 10 células na linha `y`, com as aberturas dadas.
fn wall_with(n: u128, y: f32, openings: Vec<Opening>) -> Wall {
    let points = vec![
        WorldPoint::new(0.0, y).unwrap(),
        WorldPoint::new(10.0, y).unwrap(),
    ];
    let paint = Paint::Solid(Color::rgb(0x5b, 0x56, 0x4d));
    Wall::new(
        wall_id(n),
        points,
        false,
        WallThickness::DEFAULT,
        paint,
        openings,
    )
    .unwrap()
}

fn wall(n: u128) -> Wall {
    wall_with(n, 1.0, vec![])
}

/// Chão (id 1) e uma camada de Paredes (`WALLS`) com as paredes `ids`.
fn document_with_walls(ids: &[u128]) -> MapDocument {
    let mut document = document_with_layers(1);
    let name = LayerName::new("Paredes").unwrap();
    let mut layer = Layer::walls_layer(WALLS, name);
    for &id in ids {
        layer.walls_mut().unwrap().push(wall(id));
    }
    document.layers_mut().push(layer);
    document
}

fn add(n: u128) -> EditCommand {
    EditCommand::AddWall {
        layer: WALLS,
        wall: wall(n),
    }
}

fn remove(ids: &[u128]) -> EditCommand {
    EditCommand::RemoveWalls {
        layer: WALLS,
        ids: ids.iter().map(|&id| wall_id(id)).collect(),
    }
}

fn set_locked(document: &mut MapDocument, locked: bool) {
    let command = EditCommand::SetLayerLocked { id: WALLS, locked };
    command.apply(document).unwrap();
}

/// Os quatro comandos de parede, todos sobre `layer` e sem efeito se passarem.
fn four_commands(layer: LayerId) -> Vec<EditCommand> {
    vec![
        EditCommand::AddWall {
            layer,
            wall: wall(2),
        },
        EditCommand::RemoveWalls {
            layer,
            ids: vec![wall_id(1)],
        },
        EditCommand::RestoreWalls {
            layer,
            walls: vec![(0, wall(3))],
        },
        EditCommand::ReplaceWalls {
            layer,
            walls: vec![wall(1)],
        },
    ]
}

fn assert_all_refused(commands: Vec<EditCommand>, expected: &CommandError) {
    let before = document_with_walls(&[1]);
    let mut document = before.clone();
    for command in commands {
        assert_eq!(&command.apply(&mut document).unwrap_err(), expected);
    }
    assert_eq!(document, before);
}

fn wall_ids(document: &MapDocument) -> Vec<WallId> {
    document
        .layer(WALLS)
        .unwrap()
        .walls()
        .iter()
        .map(Wall::id)
        .collect()
}

#[test]
fn add_wall_goes_on_top_and_inverse_removes_it() {
    let before = document_with_walls(&[1]);
    let mut document = before.clone();
    let inverse = add(2).apply(&mut document).unwrap();
    assert_eq!(wall_ids(&document), [wall_id(1), wall_id(2)]);
    assert_eq!(inverse, remove(&[2]));
    inverse.apply(&mut document).unwrap();
    assert_eq!(document, before);
}

#[test]
fn remove_wall_with_two_openings_restores_it_whole_at_its_index() {
    let doors = vec![opening(11, 0.25, 1.0), opening(12, 0.75, 1.0)];
    let mut before = document_with_walls(&[1, 3]);
    let walls = before.layer_mut(WALLS).unwrap().walls_mut().unwrap();
    walls.insert(1, wall_with(2, 2.0, doors));
    let mut document = before.clone();
    let inverse = remove(&[2]).apply(&mut document).unwrap();
    assert_eq!(wall_ids(&document), [wall_id(1), wall_id(3)]);
    let restored = match &inverse {
        EditCommand::RestoreWalls { walls, .. } => walls[0].clone(),
        other => unreachable!("expected RestoreWalls, got {other:?}"),
    };
    assert_eq!(restored.0, 1);
    assert_eq!(restored.1.openings().len(), 2);
    inverse.apply(&mut document).unwrap();
    assert_eq!(document, before);
}

#[test]
fn remove_several_walls_in_any_order_restores_every_index() {
    let before = document_with_walls(&[1, 2, 3, 4]);
    let mut document = before.clone();
    let inverse = remove(&[4, 2]).apply(&mut document).unwrap();
    assert_eq!(wall_ids(&document), [wall_id(1), wall_id(3)]);
    inverse.apply(&mut document).unwrap();
    assert_eq!(document, before);
}

#[test]
fn replace_walls_swaps_by_id_keeping_order_and_one_undo_restores_all() {
    let before = document_with_walls(&[1, 2, 3]);
    let mut document = before.clone();
    let moved = vec![wall_with(3, 5.0, vec![]), wall_with(1, 4.0, vec![])];
    let replace = EditCommand::ReplaceWalls {
        layer: WALLS,
        walls: moved.clone(),
    };
    let inverse = replace.apply(&mut document).unwrap();
    let now = document.layer(WALLS).unwrap().walls();
    assert_eq!(now[0], moved[1]);
    assert_eq!(now[1], wall(2));
    assert_eq!(now[2], moved[0]);
    inverse.apply(&mut document).unwrap();
    assert_eq!(document, before);
}

#[test]
fn replace_walls_changing_only_an_opening_width_undoes_exactly() {
    let mut before = document_with_walls(&[]);
    let walls = before.layer_mut(WALLS).unwrap().walls_mut().unwrap();
    walls.push(wall_with(1, 1.0, vec![opening(11, 0.5, 1.0)]));
    let mut document = before.clone();
    let wider = wall_with(1, 1.0, vec![opening(11, 0.5, 2.0)]);
    let inverse = EditCommand::ReplaceWalls {
        layer: WALLS,
        walls: vec![wider.clone()],
    }
    .apply(&mut document)
    .unwrap();
    assert_eq!(document.layer(WALLS).unwrap().walls(), [wider]);
    inverse.apply(&mut document).unwrap();
    assert_eq!(document, before);
}

#[test]
fn wall_commands_on_a_floor_layer_refuse_with_wrong_layer_kind() {
    let expected = CommandError::WrongLayerKind {
        id: LayerId::FIRST,
        expected: "walls",
    };
    assert_all_refused(four_commands(LayerId::FIRST), &expected);
}

#[test]
fn shape_commands_on_a_walls_layer_refuse_with_wrong_layer_kind() {
    let mut document = document_with_walls(&[1]);
    let before = document.clone();
    let shape = with_shapes(layer(5), &[7]).shapes()[0].clone();
    let expected = CommandError::WrongLayerKind {
        id: WALLS,
        expected: "floor",
    };
    let add_shape = EditCommand::AddShape {
        layer: WALLS,
        shape,
    };
    let remove_shapes = EditCommand::RemoveShapes {
        layer: WALLS,
        ids: vec![],
    };
    for command in [add_shape, remove_shapes] {
        assert_eq!(command.apply(&mut document).unwrap_err(), expected);
    }
    assert_eq!(document, before);
}

#[test]
fn locked_layer_refuses_all_four_commands() {
    let mut before = document_with_walls(&[1]);
    set_locked(&mut before, true);
    let mut document = before.clone();
    let locked = CommandError::LayerLocked { id: WALLS };
    for command in four_commands(WALLS) {
        assert_eq!(command.apply(&mut document).unwrap_err(), locked);
    }
    assert_eq!(document, before);
}

#[test]
fn unknown_layer_refuses_with_layer_not_found() {
    let mut document = document_with_walls(&[]);
    let command = EditCommand::AddWall {
        layer: layer_id(99),
        wall: wall(1),
    };
    let refused = command.apply(&mut document).unwrap_err();
    assert_eq!(refused, CommandError::LayerNotFound { id: layer_id(99) });
}

#[test]
fn wall_id_from_another_layer_refuses_with_wall_not_found() {
    let mut before = document_with_walls(&[1]);
    let other = Layer::walls_layer(layer_id(3), LayerName::new("Outras").unwrap());
    before.layers_mut().push(other);
    let outside = before.layer_mut(layer_id(3)).unwrap();
    outside.walls_mut().unwrap().push(wall(5));
    let mut document = before.clone();
    let expected = CommandError::WallNotFound { id: wall_id(5) };
    let replace = EditCommand::ReplaceWalls {
        layer: WALLS,
        walls: vec![wall(5)],
    };
    for command in [remove(&[1, 5]), replace] {
        assert_eq!(command.apply(&mut document).unwrap_err(), expected);
    }
    assert_eq!(document, before);
}

#[test]
fn repeated_wall_id_in_the_document_refuses_duplicate_id() {
    let before = document_with_walls(&[1]);
    let mut document = before.clone();
    let refused = add(1).apply(&mut document).unwrap_err();
    let id = Uuid::from_u128(1);
    assert_eq!(refused, CommandError::DuplicateId { id });
    let restore = EditCommand::RestoreWalls {
        layer: WALLS,
        walls: vec![(0, wall(1))],
    };
    assert_eq!(
        restore.apply(&mut document).unwrap_err(),
        CommandError::DuplicateId { id }
    );
    assert_eq!(document, before);
}

#[test]
fn opening_id_already_used_by_another_wall_refuses_duplicate_id() {
    let mut before = document_with_walls(&[]);
    let walls = before.layer_mut(WALLS).unwrap().walls_mut().unwrap();
    walls.push(wall_with(1, 1.0, vec![opening(11, 0.5, 1.0)]));
    walls.push(wall(2));
    let mut document = before.clone();
    let stealing = wall_with(2, 2.0, vec![opening(11, 0.5, 1.0)]);
    let replace = EditCommand::ReplaceWalls {
        layer: WALLS,
        walls: vec![stealing.clone()],
    };
    let expected = CommandError::DuplicateId {
        id: Uuid::from_u128(11),
    };
    assert_eq!(replace.apply(&mut document).unwrap_err(), expected);
    let new_wall = EditCommand::AddWall {
        layer: WALLS,
        wall: wall_with(3, 3.0, stealing.openings().to_vec()),
    };
    assert_eq!(new_wall.apply(&mut document).unwrap_err(), expected);
    assert_eq!(document, before);
}

#[test]
fn replacing_a_wall_may_keep_its_own_opening_ids() {
    let mut document = document_with_walls(&[]);
    let walls = document.layer_mut(WALLS).unwrap().walls_mut().unwrap();
    walls.push(wall_with(1, 1.0, vec![opening(11, 0.5, 1.0)]));
    let moved = wall_with(1, 3.0, vec![opening(11, 0.5, 1.0)]);
    let replace = EditCommand::ReplaceWalls {
        layer: WALLS,
        walls: vec![moved],
    };
    assert!(replace.apply(&mut document).is_ok());
}

#[test]
fn restore_index_past_the_end_refuses_citing_the_range() {
    let before = document_with_walls(&[1]);
    let mut document = before.clone();
    let restore = EditCommand::RestoreWalls {
        layer: WALLS,
        walls: vec![(2, wall(2))],
    };
    let refused = restore.apply(&mut document).unwrap_err();
    assert_eq!(refused, CommandError::IndexOutOfRange { index: 2, len: 1 });
    assert_eq!(document, before);
}

#[test]
fn checks_run_layer_then_kind_then_lock_then_ids() {
    let mut document = document_with_walls(&[1]);
    set_locked(&mut document, true);
    let floor_add = EditCommand::AddWall {
        layer: LayerId::FIRST,
        wall: wall(1),
    };
    let wrong_kind = floor_add.apply(&mut document).unwrap_err();
    assert!(matches!(wrong_kind, CommandError::WrongLayerKind { .. }));
    let locked = add(1).apply(&mut document).unwrap_err();
    assert_eq!(locked, CommandError::LayerLocked { id: WALLS });
    set_locked(&mut document, false);
    let restore = EditCommand::RestoreWalls {
        layer: WALLS,
        walls: vec![(9, wall(1))],
    };
    let repeated = restore.apply(&mut document).unwrap_err();
    assert!(matches!(repeated, CommandError::DuplicateId { .. }));
}

#[test]
fn batch_with_an_invalid_replace_at_the_end_undoes_the_earlier_commands() {
    let before = document_with_walls(&[1]);
    let mut document = before.clone();
    let batch = EditCommand::Batch(vec![
        add(2),
        remove(&[1]),
        EditCommand::ReplaceWalls {
            layer: WALLS,
            walls: vec![wall(77)],
        },
    ]);
    let refused = batch.apply(&mut document).unwrap_err();
    assert_eq!(refused, CommandError::WallNotFound { id: wall_id(77) });
    assert_eq!(document, before);
}

#[test]
fn history_keeps_200_wall_steps_and_undoes_them_back_to_the_start() {
    let first = document_with_walls(&[]);
    let mut document = first.clone();
    let mut history = History::new(HISTORY_LIMIT);
    for n in 1..=200_u128 {
        history.execute(&mut document, add(n)).unwrap();
    }
    assert_eq!(document.layer(WALLS).unwrap().walls().len(), 200);
    while history.undo(&mut document).unwrap() {}
    assert_eq!(document, first);
    while history.redo(&mut document).unwrap() {}
    assert_eq!(document.layer(WALLS).unwrap().walls().len(), 200);
}

#[test]
fn wall_and_shape_commands_on_a_lighting_layer_refuse_with_wrong_layer_kind() {
    let mut document = document_with_walls(&[1]);
    let id = layer_id(9);
    document.layers_mut().push(lighting(9));
    let before = document.clone();
    for command in four_commands(id) {
        let expected = CommandError::WrongLayerKind {
            id,
            expected: "walls",
        };
        assert_eq!(command.apply(&mut document), Err(expected));
    }
    let shape = with_shapes(layer(5), &[7]).shapes()[0].clone();
    let add = EditCommand::AddShape { layer: id, shape };
    let expected = CommandError::WrongLayerKind {
        id,
        expected: "floor",
    };
    assert_eq!(add.apply(&mut document), Err(expected));
    assert_eq!(document, before);
}
