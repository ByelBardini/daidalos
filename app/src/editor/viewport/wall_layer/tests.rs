use std::rc::Rc;
use std::sync::Arc;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    Color, ContentHash, DocumentName, GridSettings, Layer, LayerName, Opacity, OpeningSprite,
    OpeningWidth, Paint, SegmentFraction, TextureId, TextureRef, TextureScale, WallThickness,
};
use daidalos_core::geometry::PixelsPerCell;
use uuid::Uuid;

use super::*;
use crate::editor::viewport::{Viewport, ViewportProps};
use crate::services::{InMemoryTextureStore, TextureStore};

const STONE: Color = Color::rgb(0x5b, 0x56, 0x4d);

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).unwrap()
}

fn view() -> (Camera, ViewportSize) {
    let camera = Camera::new(point(0.0, 0.0), PixelsPerCell::DEFAULT);
    (camera, ViewportSize::new(956.0, 718.0).unwrap())
}

fn opening(kind: OpeningKind) -> Opening {
    Opening {
        id: OpeningId::from_uuid(Uuid::from_u128(9)),
        kind,
        segment: 0,
        center: SegmentFraction::MIDDLE,
        width: OpeningWidth::DEFAULT,
        sprite: OpeningSprite::DoorWood,
        open: false,
        flip_x: false,
        flip_y: false,
    }
}

/// Parede reta de 6 células, de (1, 2) a (7, 2).
fn straight(paint: Paint, thickness: f32, openings: Vec<Opening>) -> Wall {
    Wall::new(
        WallId::from_uuid(Uuid::from_u128(1)),
        vec![point(1.0, 2.0), point(7.0, 2.0)],
        false,
        WallThickness::new(thickness).unwrap(),
        paint,
        openings,
    )
    .unwrap()
}

fn walls_id() -> LayerId {
    LayerId::from_uuid(Uuid::from_u128(5))
}

fn map_with(wall: Wall) -> MapDocument {
    let mut map = MapDocument::new(DocumentName::new("Cripta").unwrap());
    let layer = Layer::walls_layer(walls_id(), LayerName::new("Paredes").unwrap());
    EditCommand::AddLayer { layer, index: 1 }
        .apply(&mut map)
        .unwrap();
    EditCommand::AddWall {
        layer: walls_id(),
        wall,
    }
    .apply(&mut map)
    .unwrap();
    map
}

fn render_with(map: MapDocument, store: Option<Arc<dyn TextureStore>>) -> String {
    let (camera, size) = view();
    let props = ViewportProps::builder()
        .camera(camera)
        .size(size)
        .grid(GridSettings::default())
        .document(Some(Rc::new(map)))
        .build();
    let mut dom = VirtualDom::new_with_props(Viewport, props);
    if let Some(store) = store {
        dom.insert_any_root_context(Box::new(store));
    }
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

fn render(wall: Wall) -> String {
    render_with(map_with(wall), None)
}

fn solid(openings: Vec<Opening>) -> Wall {
    straight(Paint::Solid(STONE), 0.2, openings)
}

fn only_walls(map: &MapDocument) -> Vec<WallSvg> {
    let (camera, size) = view();
    wall_layer(camera, size, map).unwrap().remove(0).walls
}

#[test]
fn straight_wall_is_a_mitered_polyline_of_the_thickness_in_pixels() {
    let html = render(solid(Vec::new()));
    assert!(html.contains("points=\"70.0,140.0 490.0,140.0\""), "{html}");
    assert!(
        html.contains("stroke=\"#5b564d\" stroke-width=\"14\""),
        "{html}"
    );
    assert!(html.contains("stroke-linejoin=\"miter\""), "{html}");
}

#[test]
fn door_splits_the_wall_and_fills_the_gap_with_a_leaf() {
    let html = render(solid(vec![opening(OpeningKind::Door)]));
    assert_eq!(html.matches("<polyline").count(), 2, "{html}");
    assert!(html.contains("class=\"wall-door\""), "{html}");
    assert!(
        html.contains("<rect x=\"245\" y=\"133\" width=\"70\" height=\"14\""),
        "{html}"
    );
    assert!(!html.contains("<line"), "{html}");
}

#[test]
fn window_is_a_glass_rect_with_a_center_line() {
    let html = render(solid(vec![opening(OpeningKind::Window)]));
    assert!(html.contains("class=\"wall-window\""), "{html}");
    assert!(
        html.contains("<line x1=\"245\" y1=\"140\" x2=\"315\" y2=\"140\""),
        "{html}"
    );
}

#[test]
fn opening_turns_with_its_segment() {
    let wall = Wall::new(
        WallId::from_uuid(Uuid::from_u128(1)),
        vec![point(2.0, 1.0), point(2.0, 5.0)],
        false,
        WallThickness::DEFAULT,
        Paint::Solid(STONE),
        vec![opening(OpeningKind::Door)],
    )
    .unwrap();
    let html = render(wall);
    assert!(html.contains("transform=\"rotate(90 140 210)\""), "{html}");
}

fn textured(texture: TextureRef) -> Wall {
    let paint = Paint::Texture {
        texture,
        scale: TextureScale::DEFAULT,
        fallback: STONE,
    };
    straight(paint, 0.2, Vec::new())
}

#[test]
fn cached_texture_paints_the_wall_from_the_single_defs() {
    let builtin = TextureRef::Builtin {
        id: TextureId::new("pedra-lisa").unwrap(),
    };
    let html = render(textured(builtin));
    assert!(html.contains("stroke=\"url(#tex-b-pedra-lisa-"), "{html}");
    assert_eq!(html.matches("<defs").count(), 1, "{html}");
    assert!(!html.contains("data-texture-missing"), "{html}");
}

#[test]
fn absent_texture_paints_the_fallback_and_marks_the_wall() {
    let hash = ContentHash::from_hex(&"ab".repeat(32)).unwrap();
    let store: Arc<dyn TextureStore> = Arc::new(InMemoryTextureStore::default());
    let map = map_with(textured(TextureRef::Upload { hash }));
    let html = render_with(map, Some(store));
    assert!(html.contains("stroke=\"#5b564d\""), "{html}");
    assert!(html.contains("data-texture-missing=\"true\""), "{html}");
}

#[test]
fn wall_outside_the_visible_cells_is_not_drawn() {
    let far = Wall::new(
        WallId::from_uuid(Uuid::from_u128(1)),
        vec![point(100.0, 100.0), point(104.0, 100.0)],
        false,
        WallThickness::DEFAULT,
        Paint::Solid(STONE),
        Vec::new(),
    )
    .unwrap();
    assert_eq!(only_walls(&map_with(far)), Vec::new());
}

#[test]
fn hairline_wall_keeps_half_a_pixel() {
    let thin = straight(Paint::Solid(STONE), 0.001, Vec::new());
    assert!((only_walls(&map_with(thin))[0].width - 0.5).abs() < 1e-6);
}

#[test]
fn hidden_layer_is_not_drawn() {
    let mut map = map_with(solid(Vec::new()));
    EditCommand::SetLayerVisible {
        id: walls_id(),
        visible: false,
    }
    .apply(&mut map)
    .unwrap();
    assert!(!render_with(map, None).contains("<polyline"));
}

#[test]
fn layer_opacity_sits_on_the_group_above_the_floor_below_it() {
    let mut map = map_with(solid(Vec::new()));
    EditCommand::SetLayerOpacity {
        id: walls_id(),
        opacity: Opacity::new(0.4).unwrap(),
    }
    .apply(&mut map)
    .unwrap();
    let html = render_with(map.clone(), None);
    let walls = html.find("class=\"map-layer\" opacity=\"0.4\"").unwrap();
    assert!(
        html.find("class=\"map-layer\" opacity=\"1\"").unwrap() < walls,
        "{html}"
    );
    EditCommand::MoveLayer {
        id: walls_id(),
        to_index: 0,
    }
    .apply(&mut map)
    .unwrap();
    let html = render_with(map, None);
    let walls = html.find("class=\"map-layer\" opacity=\"0.4\"").unwrap();
    assert!(
        walls < html.find("class=\"map-layer\" opacity=\"1\"").unwrap(),
        "{html}"
    );
}

#[test]
fn walls_layer_without_walls_adds_no_group() {
    let map = MapDocument::new(DocumentName::new("Cripta").unwrap());
    let html = render_with(map, None);
    assert_eq!(html.matches("class=\"map-layer\"").count(), 1, "{html}");
}
