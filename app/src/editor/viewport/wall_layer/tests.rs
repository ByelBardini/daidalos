use std::rc::Rc;
use std::sync::Arc;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    Color, ContentHash, DocumentName, GridSettings, Layer, LayerName, Opacity, Opening, OpeningId,
    OpeningKind, OpeningSprite, OpeningWidth, Paint, Rotation, SegmentFraction, TextureId,
    TextureOffset, TextureRef, TextureScale, WallThickness,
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
        sprite: OpeningSprite::default_for(kind),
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

/// As fatias na ordem em que saem: `(matrix, viewBox)`.
fn slices_of(html: &str) -> Vec<(&str, &str)> {
    fn attribute<'a>(chunk: &'a str, name: &str) -> &'a str {
        let value = &chunk[chunk.find(name).unwrap() + name.len()..];
        &value[..value.find('"').unwrap()]
    }
    html.split("<g transform=\"matrix(")
        .skip(1)
        .map(|chunk| {
            let matrix = &chunk[..chunk.find(')').unwrap()];
            (matrix, attribute(chunk, "viewBox=\""))
        })
        .collect()
}

#[test]
fn closed_door_is_three_slices_of_the_sprite_between_two_jambs() {
    let html = render(solid(vec![opening(OpeningKind::Door)]));
    assert_eq!(html.matches("<polyline").count(), 2, "{html}");
    assert!(html.contains("class=\"wall-door\""), "{html}");
    assert!(html.contains("href=\"data:image/png;base64,"), "{html}");
    assert_eq!(
        slices_of(&html),
        [
            ("17.500 0.000 0.000 39.200 245.000 120.400", "0 0 70 160"),
            ("35.000 0.000 0.000 39.200 262.500 120.400", "70 0 140 160"),
            ("17.500 0.000 0.000 39.200 297.500 120.400", "210 0 70 160"),
        ],
        "{html}"
    );
    for jamb in [
        "245.0,129.5 250.6,129.5 250.6,150.5 245.0,150.5",
        "315.0,129.5 309.4,129.5 309.4,150.5 315.0,150.5",
    ] {
        let polygon = format!("<polygon points=\"{jamb}\" fill=\"#5b564d\"");
        assert!(html.contains(&polygon), "{html}");
    }
}

#[test]
fn window_uses_its_own_sprite_inside_the_window_group() {
    let html = render(solid(vec![opening(OpeningKind::Window)]));
    assert!(html.contains("class=\"wall-window\""), "{html}");
    assert!(html.contains("id=\"opening-sprite-WindowGlass\""), "{html}");
    let uses = html.matches("href=\"#opening-sprite-WindowGlass\"").count();
    assert_eq!(uses, 3, "{html}");
}

#[test]
fn open_mirrored_door_swings_from_the_other_end_to_the_other_side() {
    let door = Opening {
        open: true,
        flip_x: true,
        flip_y: true,
        ..opening(OpeningKind::Door)
    };
    let html = render(solid(vec![door]));
    assert_eq!(
        slices_of(&html)[0],
        ("0.000 -17.500 39.200 0.000 295.400 140.000", "0 0 70 160"),
        "{html}"
    );
}

#[test]
fn two_equal_doors_in_two_layers_share_one_definition() {
    let mut map = map_with(solid(vec![opening(OpeningKind::Door)]));
    let other = LayerId::from_uuid(Uuid::from_u128(6));
    let layer = Layer::walls_layer(other, LayerName::new("Outras").unwrap());
    EditCommand::AddLayer { layer, index: 2 }
        .apply(&mut map)
        .unwrap();
    let door = Opening {
        id: OpeningId::from_uuid(Uuid::from_u128(10)),
        ..opening(OpeningKind::Door)
    };
    let wall = Wall::new(
        WallId::from_uuid(Uuid::from_u128(2)),
        vec![point(1.0, 5.0), point(7.0, 5.0)],
        false,
        WallThickness::DEFAULT,
        Paint::Solid(STONE),
        vec![door],
    )
    .unwrap();
    EditCommand::AddWall { layer: other, wall }
        .apply(&mut map)
        .unwrap();
    let html = render_with(map, None);
    assert_eq!(html.matches("data:image/png").count(), 1, "{html}");
    let defined = "<defs><image id=\"opening-sprite-DoorWood\"";
    assert!(html.contains(defined), "{html}");
    let uses = html.matches("href=\"#opening-sprite-DoorWood\"").count();
    assert_eq!(uses, 6, "{html}");
}

/// Parede acima da vista: só a folha aberta, de 4 células, chega nela.
fn wall_above_the_view(open: bool) -> Wall {
    let door = Opening {
        width: OpeningWidth::new(4.0).unwrap(),
        open,
        ..opening(OpeningKind::Door)
    };
    Wall::new(
        WallId::from_uuid(Uuid::from_u128(1)),
        vec![point(1.0, -2.0), point(7.0, -2.0)],
        false,
        WallThickness::DEFAULT,
        Paint::Solid(STONE),
        vec![door],
    )
    .unwrap()
}

#[test]
fn culling_keeps_a_wall_whose_open_leaf_alone_is_in_view() {
    assert_eq!(
        only_walls(&map_with(wall_above_the_view(false))),
        Vec::new()
    );
    assert_eq!(only_walls(&map_with(wall_above_the_view(true))).len(), 1);
}

fn textured(texture: TextureRef) -> Wall {
    let paint = Paint::Texture {
        texture,
        scale: TextureScale::DEFAULT,
        fallback: STONE,
        rotation: Rotation::default(),
        offset: TextureOffset::default(),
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
