use daidalos_core::document::{
    BrushWidth, Color, DocumentName, Layer, LayerContent, LayerName, MapDocument, Opening,
    OpeningId, OpeningKind, OpeningSprite, OpeningWidth, Paint, SegmentFraction, WallThickness,
};
use daidalos_core::geometry::PixelsPerCell;
use uuid::Uuid;

use super::*;
use crate::editor::erasing::LayerEraser;
use crate::editor::map_editing::MapEditing;
use crate::editor::paint_settings::EraserMode;

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).expect("finite")
}

fn id(n: u128) -> WallId {
    WallId::from_uuid(Uuid::from_u128(n))
}

fn layer() -> LayerId {
    LayerId::from_uuid(Uuid::from_u128(99))
}

fn door(n: u128, along: f32) -> Opening {
    Opening {
        id: OpeningId::from_uuid(Uuid::from_u128(n)),
        kind: OpeningKind::Door,
        segment: 0,
        center: SegmentFraction::new(along / 8.0).expect("fraction"),
        width: OpeningWidth::DEFAULT,
        sprite: OpeningSprite::DoorWood,
        open: false,
        flip_x: false,
        flip_y: false,
    }
}

/// Parede horizontal de `length` células em `y`.
fn wall(n: u128, y: f32, length: f32, openings: Vec<Opening>) -> Wall {
    Wall::new(
        id(n),
        vec![point(0.0, y), point(length, y)],
        false,
        WallThickness::DEFAULT,
        Paint::Solid(Color::rgb(0, 0, 0)),
        openings,
    )
    .expect("valid wall")
}

fn dragged(mode: EraserMode, path: &[(f32, f32)], walls: &[Wall]) -> Option<EditCommand> {
    let settings = PaintSettings {
        eraser_mode: mode,
        eraser_width: BrushWidth::new(1.0).expect("in range"),
        ..PaintSettings::default()
    };
    let camera = Camera::new(point(0.0, 0.0), PixelsPerCell::DEFAULT);
    let content = LayerContent::Walls {
        walls: walls.to_vec(),
    };
    let first = point(path[0].0, path[0].1);
    let mut eraser = LayerEraser::start(&settings, camera, first, &content);
    for &(x, y) in &path[1..] {
        eraser.extend(camera, point(x, y));
    }
    let mut next = 100;
    eraser.command(layer(), || {
        next += 1;
        id(next)
    })
}

/// Aplica o comando, confere que um undo devolve tudo e dá as paredes depois.
fn applied(command: EditCommand, walls: &[Wall]) -> Vec<Wall> {
    let mut map = MapDocument::new(DocumentName::new("Cripta").expect("name"));
    let empty = Layer::walls_layer(layer(), LayerName::new("Paredes").expect("name"));
    let add = EditCommand::AddLayer {
        layer: empty,
        index: 1,
    };
    add.apply(&mut map).expect("adds the layer");
    for wall in walls.iter().cloned() {
        let add = EditCommand::AddWall {
            layer: layer(),
            wall,
        };
        add.apply(&mut map).expect("adds the wall");
    }
    let mut editing = MapEditing::new(map);
    let before = editing.document().clone();
    editing.execute(command).expect("accepted");
    let after = editing.document().layer(layer()).expect("walls");
    let after = after.walls().to_vec();
    assert!(editing.undo().expect("undo"));
    assert_eq!(editing.document(), &before);
    after
}

/// `(id, x inicial, x final, portas)` de cada parede, ao centésimo de célula.
fn spans(walls: &[Wall]) -> Vec<(WallId, f32, f32, usize)> {
    let span = |wall: &Wall| {
        let last = wall.points()[wall.points().len() - 1];
        let start = wall.points()[0];
        let near = |x: f32| (x * 100.0).round() / 100.0;
        let openings = wall.openings().len();
        (wall.id(), near(start.x()), near(last.x()), openings)
    };
    walls.iter().map(span).collect()
}

#[test]
fn piece_eraser_splits_a_wall_and_keeps_the_new_piece_right_above_it() {
    let walls = [wall(1, 0.0, 8.0, Vec::new()), wall(2, 4.0, 8.0, Vec::new())];
    let command = dragged(EraserMode::Piece, &[(4.0, -1.0), (4.0, 1.0)], &walls).expect("cut");
    assert!(
        matches!(
            &command,
            EditCommand::Batch(steps) if matches!(
                steps.as_slice(),
                [
                    EditCommand::ReplaceWalls { walls: first, .. },
                    EditCommand::RestoreWalls { walls: added, .. },
                ] if first.len() == 1 && added.len() == 1 && added[0].0 == 1
            )
        ),
        "{command:?}"
    );
    assert_eq!(
        spans(&applied(command, &walls)),
        [
            (id(1), 0.0, 3.5, 0),
            (id(101), 4.5, 8.0, 0),
            (id(2), 0.0, 8.0, 0)
        ]
    );
}

#[test]
fn two_cuts_and_a_vanished_wall_in_one_drag_keep_the_draw_order() {
    let walls = [
        wall(1, 0.0, 8.0, Vec::new()),
        wall(2, 1.0, 0.5, Vec::new()),
        wall(3, 2.0, 8.0, Vec::new()),
    ];
    // Desce em x = 4 e corta a 1 e a 3, sem chegar à curta.
    let path = [(4.0, -1.0), (4.0, 3.0)];
    let command = dragged(EraserMode::Piece, &path, &walls).expect("two cuts");
    let ids: Vec<WallId> = applied(command, &walls).iter().map(Wall::id).collect();
    assert_eq!(ids, [id(1), id(101), id(2), id(3), id(102)]);
    // Com o desvio por cima da curta, ela some no mesmo arraste.
    let path = [(4.0, -1.0), (4.0, 1.0), (0.25, 1.0), (4.0, 1.0), (4.0, 3.0)];
    let after = applied(
        dragged(EraserMode::Piece, &path, &walls).expect("all three"),
        &walls,
    );
    let ids: Vec<WallId> = after.iter().map(Wall::id).collect();
    assert!(!ids.contains(&id(2)), "{ids:?}");
    assert_eq!(ids.first(), Some(&id(1)));
    assert!(
        after
            .iter()
            .all(|wall| (wall.points()[0].y() - 1.0).abs() > 0.5)
    );
    let heights: Vec<f32> = after.iter().map(|wall| wall.points()[0].y()).collect();
    assert!(
        heights.windows(2).all(|pair| pair[0] <= pair[1]),
        "{heights:?}"
    );
}

#[test]
fn a_wall_covered_by_the_stroke_is_removed() {
    let walls = [wall(1, 0.0, 0.5, Vec::new())];
    let command = dragged(EraserMode::Piece, &[(0.25, 0.0)], &walls);
    assert_eq!(
        command,
        Some(EditCommand::RemoveWalls {
            layer: layer(),
            ids: vec![id(1)]
        })
    );
}

#[test]
fn item_eraser_removes_each_whole_wall_the_fast_drag_crosses() {
    let walls = [wall(1, 0.0, 8.0, Vec::new()), wall(2, 4.0, 8.0, Vec::new())];
    let command = dragged(EraserMode::Item, &[(4.0, -3.0), (4.0, 7.0)], &walls);
    assert_eq!(
        command,
        Some(EditCommand::RemoveWalls {
            layer: layer(),
            ids: vec![id(1), id(2)]
        })
    );
}

#[test]
fn touching_a_door_takes_only_the_door_and_a_second_drag_cuts() {
    let walls = [wall(1, 0.0, 8.0, vec![door(11, 2.0)])];
    for mode in [EraserMode::Piece, EraserMode::Item] {
        let command = dragged(mode, &[(2.0, 0.0)], &walls).expect("the door");
        let after = applied(command, &walls);
        assert_eq!(spans(&after), [(id(1), 0.0, 8.0, 0)], "{mode:?}");
    }
    let without = [wall(1, 0.0, 8.0, Vec::new())];
    let again = dragged(EraserMode::Piece, &[(2.0, 0.0)], &without).expect("cuts");
    assert_eq!(
        spans(&applied(again, &without)),
        [(id(1), 0.0, 1.5, 0), (id(101), 2.5, 8.0, 0)]
    );
}

#[test]
fn a_drag_from_a_door_along_the_wall_does_not_cut_the_gap_it_left() {
    let walls = [wall(1, 0.0, 8.0, vec![door(11, 2.0)])];
    let command = dragged(EraserMode::Piece, &[(2.0, 0.0), (6.0, 0.0)], &walls).expect("cut");
    assert_eq!(
        spans(&applied(command, &walls)),
        [(id(1), 0.0, 2.5, 0), (id(101), 6.5, 8.0, 0)]
    );
}

#[test]
fn dragging_far_from_every_wall_gives_no_command() {
    let walls = [wall(1, 0.0, 8.0, vec![door(11, 2.0)])];
    for mode in [EraserMode::Piece, EraserMode::Item] {
        assert_eq!(
            dragged(mode, &[(2.0, 5.0), (6.0, 5.0)], &walls),
            None,
            "{mode:?}"
        );
    }
}
