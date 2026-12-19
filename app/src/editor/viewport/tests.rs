use super::*;
use daidalos_core::document::{GridThickness, Opacity, Paint, Rotation, TextureOffset};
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

mod map_layers {
    use std::rc::Rc;

    use daidalos_core::commands::EditCommand;
    use daidalos_core::document::{AreaFill, DocumentName, LayerId, MapDocument, ShapeId};
    use daidalos_core::geometry::{ShapeGeometry, WorldRect};
    use uuid::Uuid;

    use super::*;

    fn point(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).expect("test point is finite")
    }

    fn fill(id: u128, geometry: ShapeGeometry) -> AreaFill {
        let id = ShapeId::from_uuid(Uuid::from_u128(id));
        AreaFill::new(
            id,
            geometry,
            Some(Paint::Solid(Color::rgb(0x8a, 0x82, 0x73))),
            None,
        )
    }

    /// Sala (retângulo), poço (elipse) e corredor (polígono) na camada Chão.
    fn crypt() -> MapDocument {
        let mut map = MapDocument::new(DocumentName::new("Cripta").expect("valid name"));
        let room = WorldRect::from_corners(point(1.0, 1.0), point(9.0, 7.0));
        let corridor = vec![point(9.0, 3.0), point(11.0, 3.0), point(11.0, 1.5)];
        let shapes = [
            fill(1, ShapeGeometry::rect(room).expect("valid rect")),
            fill(
                2,
                ShapeGeometry::ellipse(point(5.0, 4.0), 1.5, 1.5).expect("valid"),
            ),
            fill(3, ShapeGeometry::polygon(corridor).expect("valid polygon")),
        ];
        for shape in shapes {
            EditCommand::AddShape {
                layer: LayerId::FIRST,
                shape,
            }
            .apply(&mut map)
            .expect("the floor layer takes the shape");
        }
        map
    }

    fn render_map(document: Option<Rc<MapDocument>>) -> String {
        let props = ViewportProps::builder()
            .camera(camera_at(-1.0, -1.0, 70.0))
            .size(screen_956_by_718())
            .grid(GridSettings::default())
            .document(document)
            .build();
        let mut dom = VirtualDom::new_with_props(Viewport, props);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn layers_sit_between_the_background_and_the_grid() {
        let html = render_map(Some(Rc::new(crypt())));
        let background = html.find("<rect width=\"100%\"").expect("background");
        let layer = html.find("class=\"map-layer\"").expect("the floor layer");
        let grid = html.find("class=\"viewport-grid\"").expect("grid");
        assert!(background < layer && layer < grid, "{html}");
    }

    #[test]
    fn draws_each_shape_kind_with_the_polygon_even_odd() {
        let html = render_map(Some(Rc::new(crypt())));
        assert!(
            html.contains(
                "<rect x=\"140\" y=\"140\" width=\"560\" height=\"420\" fill=\"#8a8273\""
            ),
            "{html}"
        );
        assert!(
            html.contains("<ellipse cx=\"420\" cy=\"350\" rx=\"105\" ry=\"105\""),
            "{html}"
        );
        assert!(
            html.contains("points=\"700.0,280.0 840.0,280.0 840.0,175.0\" fill-rule=\"evenodd\""),
            "{html}"
        );
    }

    #[test]
    fn layer_group_carries_the_layer_opacity() {
        let mut map = crypt();
        let opacity = Opacity::new(0.4).expect("0.4 is an opacity");
        EditCommand::SetLayerOpacity {
            id: LayerId::FIRST,
            opacity,
        }
        .apply(&mut map)
        .expect("the floor layer exists");
        let html = render_map(Some(Rc::new(map)));
        assert!(
            html.contains("class=\"map-layer\" opacity=\"0.4\""),
            "{html}"
        );
    }

    #[test]
    fn without_a_document_there_is_no_map_layer() {
        let html = render_map(None);
        assert!(!html.contains("map-layer"), "{html}");
        assert!(html.contains("class=\"viewport-grid\""), "{html}");
    }
}

mod textured_shapes {
    use std::rc::Rc;
    use std::sync::Arc;

    use daidalos_core::commands::EditCommand;
    use daidalos_core::document::{
        AreaFill, ContentHash, DocumentName, LayerId, MapDocument, ShapeId, ShapeStroke,
        StrokeWidth, TextureId, TextureRef, TextureScale,
    };
    use daidalos_core::geometry::{ShapeGeometry, WorldRect};
    use uuid::Uuid;

    use super::*;
    use crate::services::{InMemoryTextureStore, TexturePack, TextureStore};

    fn point(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).expect("test point is finite")
    }

    fn texture(id: &str, scale: f32) -> Paint {
        Paint::Texture {
            texture: TextureRef::Builtin {
                id: TextureId::new(id).expect("valid id"),
            },
            scale: TextureScale::new(scale).expect("valid scale"),
            fallback: Color::rgb(0x11, 0x22, 0x33),
            rotation: Rotation::default(),
            offset: TextureOffset::default(),
        }
    }

    fn upload(hash: &ContentHash) -> Paint {
        Paint::Texture {
            texture: TextureRef::Upload { hash: hash.clone() },
            scale: TextureScale::DEFAULT,
            fallback: Color::rgb(0x44, 0x55, 0x66),
            rotation: Rotation::default(),
            offset: TextureOffset::default(),
        }
    }

    fn room(id: u128, x: f32, fill: Option<Paint>, stroke: Option<ShapeStroke>) -> AreaFill {
        let rect = WorldRect::from_corners(point(x, 1.0), point(x + 2.0, 3.0));
        let geometry = ShapeGeometry::rect(rect).expect("valid rect");
        AreaFill::new(
            ShapeId::from_uuid(Uuid::from_u128(id)),
            geometry,
            fill,
            stroke,
        )
    }

    fn document(shapes: Vec<AreaFill>) -> Rc<MapDocument> {
        let mut map = MapDocument::new(DocumentName::new("Cripta").expect("valid name"));
        for shape in shapes {
            EditCommand::AddShape {
                layer: LayerId::FIRST,
                shape,
            }
            .apply(&mut map)
            .expect("the floor layer takes the shape");
        }
        Rc::new(map)
    }

    fn render(
        camera: Camera,
        document: Rc<MapDocument>,
        store: Option<Arc<dyn TextureStore>>,
    ) -> String {
        let props = ViewportProps::builder()
            .camera(camera)
            .size(screen_956_by_718())
            .grid(GridSettings::default())
            .document(Some(document))
            .build();
        let mut dom = VirtualDom::new_with_props(Viewport, props);
        if let Some(store) = store {
            dom.insert_any_root_context(Box::new(store));
        }
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn at_70() -> Camera {
        camera_at(0.0, 0.0, 70.0)
    }

    #[test]
    fn builtin_fill_becomes_a_world_anchored_pattern_of_scale_times_zoom() {
        let map = document(vec![room(1, 1.0, Some(texture("pedra-lisa", 2.0)), None)]);
        let html = render(camera_at(-0.5, 0.0, 70.0), map, None);
        assert!(html.contains("<pattern"), "{html}");
        assert!(html.contains(r#"patternUnits="userSpaceOnUse""#), "{html}");
        assert!(
            html.contains(r#"x="35""#) && html.contains(r#"width="140""#),
            "{html}"
        );
        assert!(
            html.contains("<image href=\"data:image/png;base64,"),
            "{html}"
        );
        assert!(html.contains(r#"fill="url(#tex-b-pedra-lisa-"#), "{html}");
        assert!(!html.contains("data-texture-missing"), "{html}");
    }

    #[test]
    fn textured_stroke_uses_the_pattern_with_the_zoomed_width() {
        let stroke = ShapeStroke {
            paint: texture("laje-escura", 1.0),
            width: StrokeWidth::new(0.1).expect("valid width"),
        };
        let map = document(vec![room(1, 1.0, None, Some(stroke))]);
        let html = render(at_70(), map, None);
        assert!(
            html.contains(r#"stroke="url(#tex-b-laje-escura-"#),
            "{html}"
        );
        assert!(html.contains(r#"stroke-width="7""#), "{html}");
    }

    #[test]
    fn same_texture_and_scale_on_two_shapes_share_one_pattern() {
        let paint = texture("pedra-lisa", 2.0);
        let map = document(vec![
            room(1, 1.0, Some(paint.clone()), None),
            room(2, 5.0, Some(paint), None),
        ]);
        let html = render(at_70(), map, None);
        assert_eq!(html.matches("<pattern").count(), 1, "{html}");
        assert_eq!(
            html.matches(r#"fill="url(#tex-b-pedra-lisa-"#).count(),
            2,
            "{html}"
        );
    }

    #[test]
    fn upload_in_the_store_is_drawn_and_absent_one_falls_back_with_a_mark() {
        let store = InMemoryTextureStore::default();
        let image = store
            .import(TexturePack::all()[1].bytes)
            .expect("valid png");
        let absent = ContentHash::from_hex(&"ab".repeat(32)).expect("64 hex digits");
        let map = document(vec![
            room(1, 1.0, Some(upload(&image.hash)), None),
            room(2, 5.0, Some(upload(&absent)), None),
        ]);
        let html = render(at_70(), map, Some(Arc::new(store)));
        assert_eq!(html.matches("<pattern").count(), 1, "{html}");
        assert!(html.contains(r##"fill="#445566""##), "{html}");
        assert_eq!(html.matches("data-texture-missing").count(), 1, "{html}");
    }

    #[test]
    fn solid_shape_has_no_pattern_and_no_mark() {
        let solid = Some(Paint::Solid(Color::rgb(0x8a, 0x82, 0x73)));
        let html = render(at_70(), document(vec![room(1, 1.0, solid, None)]), None);
        assert!(
            !html.contains("<pattern") && !html.contains("<defs"),
            "{html}"
        );
        assert!(!html.contains("data-texture-missing"), "{html}");
        assert!(html.contains(r##"fill="#8a8273""##), "{html}");
    }

    #[test]
    fn textured_shape_outside_the_view_adds_no_pattern() {
        let map = document(vec![room(1, 500.0, Some(texture("pedra-lisa", 2.0)), None)]);
        let html = render(at_70(), map, None);
        assert!(!html.contains("<pattern"), "{html}");
    }
}
