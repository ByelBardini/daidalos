use super::*;

fn world(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).unwrap()
}

fn screen(x: f32, y: f32) -> ScreenPoint {
    ScreenPoint::new(x, y).unwrap()
}

fn camera_at(x: f32, y: f32) -> Camera {
    Camera::new(world(x, y), PixelsPerCell::DEFAULT)
}

fn assert_close(actual: (f32, f32), expected: (f32, f32), tolerance: f32) {
    let gap = ((actual.0 - expected.0).abs(), (actual.1 - expected.1).abs());
    assert!(
        gap.0 <= tolerance && gap.1 <= tolerance,
        "expected {expected:?} within {tolerance}, got {actual:?}"
    );
}

#[test]
fn world_to_screen_scales_by_seventy_pixels_at_default_zoom() {
    let on_screen = camera_at(0.0, 0.0)
        .world_to_screen(world(1.0, 2.0))
        .unwrap();
    assert_eq!(on_screen, screen(70.0, 140.0));
}

#[test]
fn screen_to_world_divides_by_seventy_pixels_at_default_zoom() {
    let in_world = camera_at(0.0, 0.0)
        .screen_to_world(screen(70.0, 140.0))
        .unwrap();
    assert_eq!(in_world, world(1.0, 2.0));
}

#[test]
fn world_to_screen_and_back_returns_the_same_point() {
    let camera = Camera::new(world(-3.25, 7.5), PixelsPerCell::new(37.0).unwrap());
    for step in -10_i16..10 {
        let original = world(f32::from(step) * 1.37, f32::from(step) * -2.11);
        let on_screen = camera.world_to_screen(original).unwrap();
        let back = camera.screen_to_world(on_screen).unwrap();
        assert_close((back.x(), back.y()), (original.x(), original.y()), 1e-4);
    }
}

#[test]
fn pan_by_moves_origin_against_the_drag() {
    let mut camera = camera_at(0.0, 0.0);
    camera
        .pan_by(ScreenDelta::new(-140.0, 70.0).unwrap())
        .unwrap();
    assert_eq!(
        camera.screen_to_world(screen(0.0, 0.0)).unwrap(),
        world(2.0, -1.0)
    );
}

#[test]
fn zoom_at_keeps_the_world_point_under_the_cursor() {
    let mut camera = camera_at(1.5, -2.0);
    let cursor = screen(300.0, 200.0);
    let before = camera.screen_to_world(cursor).unwrap();
    camera.zoom_at(cursor, 2.0).unwrap();
    let after = camera.screen_to_world(cursor).unwrap();
    assert_close((after.x(), after.y()), (before.x(), before.y()), 1e-3);
    assert_eq!(camera.zoom().get(), 140.0);
}

#[test]
fn zoom_at_clamps_to_the_zoom_range() {
    let mut camera = camera_at(0.0, 0.0);
    camera.zoom_at(screen(10.0, 10.0), 100.0).unwrap();
    assert_eq!(camera.zoom(), PixelsPerCell::MAX);
    let mut camera = camera_at(0.0, 0.0);
    camera.zoom_at(screen(10.0, 10.0), 0.01).unwrap();
    assert_eq!(camera.zoom(), PixelsPerCell::MIN);
}

#[test]
fn zoom_at_refuses_invalid_factor_citing_it_and_keeps_the_camera() {
    for factor in [f32::NAN, 0.0, -1.5, f32::INFINITY] {
        let mut camera = camera_at(0.0, 0.0);
        let refused = camera.zoom_at(screen(5.0, 5.0), factor).unwrap_err();
        assert!(matches!(refused, CameraError::InvalidZoomFactor { .. }));
        assert!(refused.to_string().contains(&factor.to_string()));
        assert_eq!(camera, camera_at(0.0, 0.0));
    }
}

#[test]
fn visible_cells_covers_partially_visible_cells() {
    let size = ViewportSize::new(956.0, 718.0).unwrap();
    let cells = camera_at(0.0, 0.0).visible_cells(size).unwrap();
    assert_eq!(
        (cells.first(), cells.last()),
        (CellCoord::new(0, 0), CellCoord::new(13, 10))
    );
}

#[test]
fn visible_cells_starts_at_the_cell_holding_a_negative_origin() {
    let size = ViewportSize::new(956.0, 718.0).unwrap();
    let cells = camera_at(-0.5, -0.5).visible_cells(size).unwrap();
    assert_eq!(cells.first(), CellCoord::new(-1, -1));
}

#[test]
fn zoom_percent_is_relative_to_seventy_pixels() {
    assert_eq!(camera_at(0.0, 0.0).zoom_percent(), 100.0);
    let quarter = Camera::new(world(0.0, 0.0), PixelsPerCell::new(17.5).unwrap());
    assert_eq!(quarter.zoom_percent(), 25.0);
}

#[test]
fn screen_values_refuse_non_finite_and_negative_input() {
    assert!(ScreenPoint::new(f32::NAN, 0.0).is_err());
    assert!(ScreenDelta::new(0.0, f32::NEG_INFINITY).is_err());
    let refused = ViewportSize::new(-1.0, 718.0).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "viewport size must be finite and >= 0, got -1x718"
    );
}

#[test]
fn pan_by_that_overflows_keeps_the_camera() {
    let mut camera = Camera::new(world(-f32::MAX, 0.0), PixelsPerCell::MIN);
    let refused = camera.pan_by(ScreenDelta::new(f32::MAX, 0.0).unwrap());
    assert!(matches!(refused, Err(CameraError::World(_))));
    assert_eq!(camera.origin(), world(-f32::MAX, 0.0));
}
