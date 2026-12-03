use super::*;
use daidalos_core::document::{GridThickness, Opacity};
use daidalos_core::geometry::PixelsPerCell;

fn camera_at(x: f32, y: f32, zoom: f32) -> Camera {
    let origin = WorldPoint::new(x, y).expect("test origin is finite");
    let zoom = PixelsPerCell::new(zoom).expect("test zoom is in range");
    Camera::new(origin, zoom)
}

fn screen_956_by_718() -> ViewportSize {
    ViewportSize::new(956.0, 718.0).expect("test size is valid")
}

fn vertical_and_horizontal(path: &str) -> (usize, usize) {
    (path.matches('V').count(), path.matches('H').count())
}

fn render_viewport(camera: Camera, grid: GridSettings) -> String {
    // Pelo builder: o `background` fica no padrão da prop.
    let props = ViewportProps::builder()
        .camera(camera)
        .size(screen_956_by_718())
        .grid(grid)
        .build();
    let mut dom = VirtualDom::new_with_props(Viewport, props);
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

#[test]
fn draws_one_line_per_visible_cell_edge_at_100_percent() {
    let path = grid_path(
        camera_at(0.0, 0.0, 70.0),
        screen_956_by_718(),
        GridSettings::default(),
    )
    .expect("the default view is inside the world");
    assert_eq!(vertical_and_horizontal(&path), (14, 11), "{path}");
}

#[test]
fn draws_one_line_per_whole_column_plus_one_at_minimum_zoom() {
    let path = grid_path(
        camera_at(0.0, 0.0, 10.0),
        screen_956_by_718(),
        GridSettings::default(),
    )
    .expect("the view is inside the world");
    // 956 / 10 = 95 colunas inteiras + 1; 718 / 10 = 71 + 1.
    assert_eq!(vertical_and_horizontal(&path), (96, 72), "{path}");
}

#[test]
fn skips_the_edge_left_of_a_fractional_origin() {
    let path = grid_path(
        camera_at(0.5, 0.5, 70.0),
        screen_956_by_718(),
        GridSettings::default(),
    )
    .expect("the view is inside the world");
    assert!(!path.contains("M-35.0 -35.0V"), "{path}");
    assert!(!path.contains("M-35.0 -35.0H"), "{path}");
    assert!(path.starts_with("M35.0 -35.0V"), "{path}");
}

#[test]
fn lines_cover_the_whole_viewport() {
    let path = grid_path(
        camera_at(0.0, 0.0, 70.0),
        screen_956_by_718(),
        GridSettings::default(),
    )
    .expect("the view is inside the world");
    assert!(path.starts_with("M0.0 0.0V770.0"), "{path}");
    assert!(path.contains("M0.0 700.0H980.0"), "{path}");
}

#[test]
fn hidden_grid_has_an_empty_path() {
    let grid = GridSettings {
        visible: false,
        ..GridSettings::default()
    };
    let path = grid_path(camera_at(0.0, 0.0, 70.0), screen_956_by_718(), grid)
        .expect("a hidden grid never fails");
    assert_eq!(path, "");
}

#[test]
fn stroke_width_is_the_thickness_times_the_zoom() {
    let width = grid_stroke_width(camera_at(0.0, 0.0, 200.0), GridSettings::default());
    assert!((width - 4.0).abs() < 1e-5, "{width}");
}

#[test]
fn stroke_width_never_drops_below_half_a_pixel() {
    let grid = GridSettings {
        thickness: GridThickness::new(0.01).expect("0.01 is a valid thickness"),
        ..GridSettings::default()
    };
    let width = grid_stroke_width(camera_at(0.0, 0.0, 10.0), grid);
    assert!((width - 0.5).abs() < f32::EPSILON, "{width}");
}

#[test]
fn origin_cross_follows_the_camera() {
    let cross = origin_cross_path(camera_at(-2.0, -1.0, 70.0)).expect("origin is on screen");
    assert_eq!(cross, "M133.0 70.0h14M140.0 63.0v14");
}

#[test]
fn cell_under_negative_screen_side_rounds_down() {
    let point = ScreenPoint::new(10.0, 10.0).expect("finite");
    let cell = cell_under(camera_at(-0.5, -0.5, 70.0), point).expect("inside the world");
    assert_eq!(cell, CellCoord::new(-1, -1));
}

#[test]
fn wheel_pages_become_pixels() {
    assert!((wheel_pixels(WheelDelta::pages(0.0, -1.0, 0.0)) + 800.0).abs() < f32::EPSILON);
}

#[test]
fn renders_the_parchment_background() {
    let html = render_viewport(camera_at(0.0, 0.0, 70.0), GridSettings::default());
    assert!(
        html.contains("<rect width=\"100%\" height=\"100%\" fill=\"#d9cfb8\""),
        "{html}"
    );
}

#[test]
fn renders_the_background_it_is_given() {
    let props = ViewportProps::builder()
        .camera(camera_at(0.0, 0.0, 70.0))
        .size(screen_956_by_718())
        .grid(GridSettings::default())
        .background(daidalos_core::document::Color::rgb(0x4a, 0x55, 0x60))
        .build();
    let mut dom = VirtualDom::new_with_props(Viewport, props);
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    assert!(
        html.contains("<rect width=\"100%\" height=\"100%\" fill=\"#4a5560\""),
        "{html}"
    );
}

#[test]
fn renders_the_grid_as_one_path_at_quarter_opacity() {
    let html = render_viewport(camera_at(0.0, 0.0, 70.0), GridSettings::default());
    assert_eq!(html.matches("class=\"viewport-grid\"").count(), 1, "{html}");
    assert!(html.contains("stroke=\"#000000\""), "{html}");
    assert!(html.contains("stroke-opacity=\"0.25\""), "{html}");
    assert!(html.contains("stroke-width=\"1.4"), "{html}");
}

#[test]
fn renders_the_grid_opacity_from_the_settings() {
    let grid = GridSettings {
        opacity: Opacity::new(0.5).expect("0.5 is a valid opacity"),
        ..GridSettings::default()
    };
    let html = render_viewport(camera_at(0.0, 0.0, 70.0), grid);
    assert!(html.contains("stroke-opacity=\"0.5\""), "{html}");
}

#[test]
fn renders_the_origin_cross_in_the_guide_class() {
    let html = render_viewport(camera_at(-1.0, -1.0, 70.0), GridSettings::default());
    assert!(
        html.contains("class=\"origin-cross\" d=\"M63.0 70.0h14M70.0 63.0v14\""),
        "{html}"
    );
}

#[test]
fn dotted_grid_gets_a_dash_array() {
    let grid = GridSettings {
        style: GridLineStyle::Dotted,
        ..GridSettings::default()
    };
    let html = render_viewport(camera_at(0.0, 0.0, 70.0), grid);
    assert!(html.contains("stroke-dasharray=\"1.4"), "{html}");
}

#[test]
fn line_grid_has_no_dash_array() {
    let html = render_viewport(camera_at(0.0, 0.0, 70.0), GridSettings::default());
    assert!(!html.contains("stroke-dasharray"), "{html}");
}
