use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    Color, DocumentName, Layer, LayerName, Opacity, Paint, Rotation, ShapeStroke, StrokeWidth,
    TextureId, TextureOffset, TextureRef, TextureScale,
};
use daidalos_core::geometry::{PixelsPerCell, ShapeGeometry};
use uuid::Uuid;

use super::*;

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).unwrap()
}

fn shape_id(n: u128) -> ShapeId {
    ShapeId::from_uuid(Uuid::from_u128(n))
}

fn room(id: u128) -> AreaFill {
    let rect = WorldRect::from_corners(point(1.0, 1.0), point(9.0, 7.0));
    let geometry = ShapeGeometry::rect(rect).unwrap();
    AreaFill::new(
        shape_id(id),
        geometry,
        Some(Paint::Solid(Color::rgb(0x8a, 0x82, 0x73))),
        None,
    )
}

fn well(id: u128) -> AreaFill {
    let geometry = ShapeGeometry::ellipse(point(5.0, 4.0), 1.5, 1.5).unwrap();
    let stroke = ShapeStroke {
        paint: Paint::Solid(Color::rgb(0x5b, 0x56, 0x4d)),
        width: StrokeWidth::new(0.1).unwrap(),
    };
    AreaFill::new(
        shape_id(id),
        geometry,
        Some(Paint::Solid(Color::rgb(0x4f, 0x6f, 0x7a))),
        Some(stroke),
    )
}

fn far_away(id: u128) -> AreaFill {
    let rect = WorldRect::from_corners(point(100.0, 100.0), point(102.0, 102.0));
    let geometry = ShapeGeometry::rect(rect).unwrap();
    AreaFill::new(
        shape_id(id),
        geometry,
        Some(Paint::Solid(Color::rgb(0, 0, 0))),
        None,
    )
}

fn crypt_with(shapes: Vec<AreaFill>) -> MapDocument {
    let mut map = MapDocument::new(DocumentName::new("Cripta").unwrap());
    for shape in shapes {
        EditCommand::AddShape {
            layer: LayerId::FIRST,
            shape,
        }
        .apply(&mut map)
        .unwrap();
    }
    map
}

fn add_layer(map: &mut MapDocument, id: u128, name: &str) -> LayerId {
    let layer_id = LayerId::from_uuid(Uuid::from_u128(id));
    let layer = Layer::floor(layer_id, LayerName::new(name).unwrap());
    let index = map.layers().len();
    EditCommand::AddLayer { layer, index }.apply(map).unwrap();
    layer_id
}

/// 70 px por célula, origem em (−1, −1), a tela da fase.
fn view() -> (Camera, ViewportSize) {
    let camera = Camera::new(point(-1.0, -1.0), PixelsPerCell::DEFAULT);
    (camera, ViewportSize::new(956.0, 718.0).unwrap())
}

fn only_shapes(map: &MapDocument) -> Vec<ShapeSvg> {
    let (camera, size) = view();
    let mut layers = layer_shapes(camera, size, map).unwrap();
    assert_eq!(layers.len(), 1, "{layers:?}");
    layers.remove(0).shapes
}

#[test]
fn rectangle_goes_to_screen_pixels_through_the_camera() {
    let shapes = only_shapes(&crypt_with(vec![room(1)]));
    let expected = ScreenShape::Rect {
        x: 140.0,
        y: 140.0,
        width: 560.0,
        height: 420.0,
    };
    assert_eq!(shapes[0].outline, ItemOutline::Shape(expected));
    assert_eq!(shapes[0].fill, "#8a8273");
    assert_eq!(shapes[0].stroke, None);
}

#[test]
fn outline_only_shape_is_painted_without_fill() {
    let outline_only = AreaFill::new(shape_id(1), room(1).geometry().clone(), None, None);
    let shapes = only_shapes(&crypt_with(vec![outline_only]));
    assert_eq!(shapes[0].fill, "none");
}

#[test]
fn textured_shape_is_painted_with_its_fallback_color_until_the_texture_is_drawn() {
    let texture = Paint::Texture {
        texture: TextureRef::Builtin {
            id: TextureId::new("areia").unwrap(),
        },
        scale: TextureScale::DEFAULT,
        fallback: Color::rgb(0xc9, 0xb4, 0x8a),
        rotation: Rotation::default(),
        offset: TextureOffset::default(),
    };
    let sand = AreaFill::new(shape_id(1), room(1).geometry().clone(), Some(texture), None);
    let shapes = only_shapes(&crypt_with(vec![sand]));
    assert_eq!(shapes[0].fill, "#c9b48a");
}

#[test]
fn ellipse_goes_to_screen_with_its_stroke_scaled_by_the_zoom() {
    let shapes = only_shapes(&crypt_with(vec![well(1)]));
    let expected = ScreenShape::Ellipse {
        cx: 420.0,
        cy: 350.0,
        rx: 105.0,
        ry: 105.0,
    };
    assert_eq!(shapes[0].outline, ItemOutline::Shape(expected));
    let stroke = shapes[0].stroke.clone().unwrap();
    assert_eq!(stroke.color, "#5b564d");
    assert!((stroke.width - 7.0).abs() < 1e-4, "{stroke:?}");
}

#[test]
fn thin_stroke_far_out_keeps_half_a_pixel() {
    let geometry = ShapeGeometry::ellipse(point(5.0, 4.0), 1.5, 1.5).unwrap();
    let hairline = ShapeStroke {
        paint: Paint::Solid(Color::rgb(0, 0, 0)),
        width: StrokeWidth::new(0.01).unwrap(),
    };
    let fill = AreaFill::new(
        shape_id(1),
        geometry,
        Some(Paint::Solid(Color::rgb(1, 1, 1))),
        Some(hairline),
    );
    let camera = Camera::new(point(-1.0, -1.0), PixelsPerCell::new(10.0).unwrap());
    let size = ViewportSize::new(956.0, 718.0).unwrap();
    let map = crypt_with(vec![fill]);
    let shapes = layer_shapes(camera, size, &map).unwrap().remove(0).shapes;
    assert!((shapes[0].stroke.clone().unwrap().width - 0.5).abs() < 1e-6);
}

#[test]
fn polygon_points_are_screen_pairs_in_order() {
    let triangle =
        ShapeGeometry::polygon(vec![point(9.0, 3.0), point(11.0, 3.0), point(11.0, 1.5)]).unwrap();
    let corridor = AreaFill::new(
        shape_id(1),
        triangle,
        Some(Paint::Solid(Color::rgb(1, 2, 3))),
        None,
    );
    let shapes = only_shapes(&crypt_with(vec![corridor]));
    let expected = ScreenShape::Polygon {
        points: "700.0,280.0 840.0,280.0 840.0,175.0".to_owned(),
    };
    assert_eq!(shapes[0].outline, ItemOutline::Shape(expected));
}

#[test]
fn shapes_outside_the_view_are_culled() {
    let shapes = only_shapes(&crypt_with(vec![room(1), far_away(2), well(3)]));
    let ids: Vec<ShapeId> = shapes.iter().map(|shape| shape.id).collect();
    assert_eq!(ids, vec![shape_id(1), shape_id(3)]);
}

#[test]
fn stroke_reaching_into_the_view_keeps_the_shape() {
    // A caixa acaba em x = −1,05 (fora da vista em −1); o contorno de 0,2
    // célula entra 0,05.
    let rect = WorldRect::from_corners(point(-3.0, 0.0), point(-1.05, 2.0));
    let stroke = ShapeStroke {
        paint: Paint::Solid(Color::rgb(0, 0, 0)),
        width: StrokeWidth::new(0.2).unwrap(),
    };
    let edge = AreaFill::new(
        shape_id(1),
        ShapeGeometry::rect(rect).unwrap(),
        Some(Paint::Solid(Color::rgb(1, 1, 1))),
        Some(stroke),
    );
    assert_eq!(only_shapes(&crypt_with(vec![edge])).len(), 1);
}

#[test]
fn layers_come_bottom_up_and_hidden_ones_are_left_out() {
    let mut map = crypt_with(vec![room(1)]);
    let hidden = add_layer(&mut map, 10, "Rascunho");
    let top = add_layer(&mut map, 11, "Topo");
    EditCommand::SetLayerVisible {
        id: hidden,
        visible: false,
    }
    .apply(&mut map)
    .unwrap();
    let (camera, size) = view();
    let ids: Vec<LayerId> = layer_shapes(camera, size, &map)
        .unwrap()
        .iter()
        .map(|layer| layer.id)
        .collect();
    assert_eq!(ids, vec![LayerId::FIRST, top]);
}

#[test]
fn layer_carries_its_opacity() {
    let mut map = crypt_with(vec![room(1)]);
    EditCommand::SetLayerOpacity {
        id: LayerId::FIRST,
        opacity: Opacity::new(0.4).unwrap(),
    }
    .apply(&mut map)
    .unwrap();
    let (camera, size) = view();
    let layers = layer_shapes(camera, size, &map).unwrap();
    assert!((layers[0].opacity - 0.4).abs() < 1e-6, "{layers:?}");
}

#[test]
fn document_without_layers_draws_nothing() {
    let mut map = crypt_with(vec![]);
    EditCommand::RemoveLayer { id: LayerId::FIRST }
        .apply(&mut map)
        .unwrap();
    let (camera, size) = view();
    assert_eq!(layer_shapes(camera, size, &map).unwrap(), Vec::new());
}

fn rendered_with_texture(rotation: f32, offset: (f32, f32)) -> String {
    let paint = Paint::Texture {
        texture: TextureRef::Builtin {
            id: TextureId::new("pedra-lisa").unwrap(),
        },
        scale: TextureScale::new(2.0).unwrap(),
        fallback: Color::rgb(1, 2, 3),
        rotation: Rotation::new(rotation).unwrap(),
        offset: TextureOffset::new(offset.0, offset.1).unwrap(),
    };
    let rect = WorldRect::from_corners(point(1.0, 1.0), point(9.0, 7.0));
    let geometry = ShapeGeometry::rect(rect).unwrap();
    let map = crypt_with(vec![AreaFill::new(
        shape_id(1),
        geometry,
        Some(paint),
        None,
    )]);
    let (camera, size) = view();
    let props = MapLayersProps::builder()
        .camera(camera)
        .size(size)
        .document(Rc::new(map))
        .build();
    let mut dom = VirtualDom::new_with_props(MapLayers, props);
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

#[test]
fn texture_without_turn_has_no_pattern_transform() {
    let html = rendered_with_texture(0.0, (0.0, 0.0));
    assert!(html.contains(r#"x="70" y="70""#), "{html}");
    assert!(!html.contains("patternTransform"), "{html}");
}

#[test]
fn turned_texture_rotates_around_the_displaced_world_origin() {
    let html = rendered_with_texture(45.0, (0.5, 0.0));
    assert!(html.contains(r#"x="105" y="70""#), "{html}");
    assert!(
        html.contains(r#"patternTransform="rotate(45 105 70)""#),
        "{html}"
    );
}
