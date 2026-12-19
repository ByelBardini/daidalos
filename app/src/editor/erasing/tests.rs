use daidalos_core::document::{BrushWidth, Color, Paint, ShapeId, Wall};
use daidalos_core::geometry::{PixelsPerCell, ShapeGeometry, WorldRect};
use uuid::Uuid;

use super::*;
use crate::editor::paint_settings::EraserMode;

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).expect("finite")
}

fn floor() -> LayerContent {
    let bounds = WorldRect::from_corners(point(0.0, 0.0), point(4.0, 4.0));
    let rect = ShapeGeometry::rect(bounds).expect("has area");
    let ink = Some(Paint::Solid(Color::rgb(1, 2, 3)));
    let id = ShapeId::from_uuid(Uuid::from_u128(1));
    LayerContent::Floor {
        shapes: vec![AreaFill::new(id, rect, ink, None)],
    }
}

fn settings(mode: EraserMode) -> PaintSettings {
    PaintSettings {
        eraser_mode: mode,
        eraser_width: BrushWidth::new(1.0).expect("in range"),
        ..PaintSettings::default()
    }
}

fn no_id() -> WallId {
    unreachable!("floor and markers ask for no wall id")
}

fn camera() -> Camera {
    Camera::new(point(0.0, 0.0), PixelsPerCell::DEFAULT)
}

#[test]
fn on_a_floor_layer_it_gives_the_same_command_as_the_floor_stroke() {
    let content = floor();
    let LayerContent::Floor { shapes } = &content else {
        unreachable!("floor")
    };
    for mode in [EraserMode::Piece, EraserMode::Item] {
        let mut eraser = LayerEraser::start(&settings(mode), camera(), point(1.0, 1.0), &content);
        eraser.extend(camera(), point(3.0, 1.0));
        let mut stroke = EraserStroke::start(&settings(mode), point(1.0, 1.0), shapes);
        stroke.extend(point(3.0, 1.0), shapes);
        assert_eq!(
            eraser.floor_preview(),
            Some(stroke.preview(shapes)),
            "{mode:?}"
        );
        let expected = stroke.finish(LayerId::FIRST, shapes);
        assert!(expected.is_some(), "{mode:?}");
        assert_eq!(eraser.command(LayerId::FIRST, no_id), expected, "{mode:?}");
    }
}

#[test]
fn outside_the_floor_there_is_no_floor_preview() {
    let walls: Vec<Wall> = Vec::new();
    for content in [
        LayerContent::Walls { walls },
        LayerContent::Objects {
            objects: Vec::new(),
        },
        LayerContent::Notes { notes: Vec::new() },
    ] {
        let eraser = LayerEraser::start(
            &settings(EraserMode::Piece),
            camera(),
            point(0.0, 0.0),
            &content,
        );
        assert_eq!(eraser.floor_preview(), None, "{content:?}");
    }
}

#[test]
fn samples_end_on_the_target_and_never_leave_a_gap_wider_than_the_step() {
    let path: Vec<WorldPoint> = samples(point(0.0, 0.0), point(1.0, 0.0), 0.25).collect();
    let xs: Vec<f32> = path.iter().map(|at| at.x()).collect();
    assert_eq!(xs, [0.25, 0.5, 0.75, 1.0]);
}

#[test]
fn high_zoom_shortens_the_sample_step_to_the_reach_on_screen() {
    let close = Camera::new(
        point(0.0, 0.0),
        PixelsPerCell::new(400.0).expect("in range"),
    );
    assert!((step_for(close, point(1.0, 1.0), 8.0) - 0.02).abs() < 1e-5);
    assert!((step_for(camera(), point(1.0, 1.0), 70.0) - SAMPLE_STEP).abs() < 1e-5);
}
