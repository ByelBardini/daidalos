use uuid::Uuid;

use super::super::tests::{RED, Scene, assert_same_pixels, filled, opaque, pixel, point, rect};
use super::super::{AssetCache, TileRect};
use super::*;
use crate::document::{
    Ambient, AreaEffect, AreaId, Color, Darkness, GridLineStyle, GridSettings, GridThickness,
    LayerId, LightArea, LightId, LightIntensity, LightRadius, LightSoftness, LightSource,
    LightingSettings, MapDocument, Opacity, Opening, OpeningId, OpeningKind, OpeningSprite,
    OpeningWidth, Paint, PointLight, SegmentFraction, Wall, WallId, WallThickness,
};
use crate::geometry::ShapeGeometry;

const WHITE: Color = Color::rgb(255, 255, 255);
const BLACK: [u8; 4] = [0, 0, 0, 255];

/// Luz branca de força 1.
fn source((radius, softness): (f32, f32)) -> LightSource {
    LightSource {
        color: WHITE,
        intensity: LightIntensity::new(1.0).unwrap(),
        radius: LightRadius::new(radius).unwrap(),
        softness: LightSoftness::new(softness).unwrap(),
    }
}

fn ambient(color: Color, darkness: f32) -> Ambient {
    Ambient {
        color,
        darkness: Darkness::new(darkness).unwrap(),
    }
}

/// Mapa de 10 × 5 células com chão branco, todas as camadas escolhidas, a
/// iluminação ligada e o ambiente no breu.
fn night() -> Scene {
    let mut scene = Scene::of(vec![filled(1, rect(0.0, 0.0, 10.0, 5.0), WHITE)]);
    scene.cells = (10, 5);
    scene.layers = vec![LayerId::FIRST, LayerId::SECOND, LayerId::FOURTH];
    scene.lighting = true;
    scene.map.set_lighting(LightingSettings {
        enabled: true,
        ambient: ambient(Color::rgb(0, 0, 0), 1.0),
    });
    scene
}

fn add_light(scene: &mut Scene, at: (f32, f32), radius_softness: (f32, f32)) {
    let light = PointLight {
        id: LightId::from_uuid(Uuid::from_u128(1)),
        position: point(at.0, at.1),
        source: source(radius_softness),
    };
    let layer = scene.map.layer_mut(LayerId::FOURTH).unwrap();
    layer.lights_mut().unwrap().push(light);
}

fn add_area(scene: &mut Scene, number: u128, geometry: ShapeGeometry, effect: AreaEffect) {
    let area = LightArea {
        id: AreaId::from_uuid(Uuid::from_u128(number)),
        geometry,
        effect,
    };
    let layer = scene.map.layer_mut(LayerId::FOURTH).unwrap();
    layer.areas_mut().unwrap().push(area);
}

/// Parede em `x = 3`, de cima a baixo.
fn add_wall(scene: &mut Scene, openings: Vec<Opening>) {
    let wall = Wall::new(
        WallId::from_uuid(Uuid::from_u128(1)),
        vec![point(3.0, -1.0), point(3.0, 6.0)],
        false,
        WallThickness::DEFAULT,
        Paint::Solid(RED),
        openings,
    )
    .unwrap();
    let layer = scene.map.layer_mut(LayerId::SECOND).unwrap();
    layer.walls_mut().unwrap().push(wall);
}

fn window() -> Opening {
    Opening {
        id: OpeningId::from_uuid(Uuid::from_u128(9)),
        kind: OpeningKind::Window,
        segment: 0,
        center: SegmentFraction::MIDDLE,
        width: OpeningWidth::DEFAULT,
        sprite: OpeningSprite::WindowGlass,
        open: false,
        flip_x: false,
        flip_y: false,
    }
}

#[test]
fn lighting_off_in_the_map_or_in_the_view_leaves_the_pixels_alone() {
    let mut scene = night();
    add_light(&mut scene, (2.0, 2.5), (2.0, 0.5));
    scene.lighting = false;
    let off_in_the_view = scene.whole();
    assert_eq!(pixel(&off_in_the_view, 180, 50), opaque(WHITE));
    scene.lighting = true;
    scene.map.set_lighting(LightingSettings::default());
    assert_eq!(scene.whole(), off_in_the_view);
}

#[test]
fn full_darkness_is_black_far_from_the_light() {
    let mut scene = night();
    add_light(&mut scene, (2.0, 2.5), (2.0, 0.5));
    assert_eq!(pixel(&scene.whole(), 180, 50), BLACK);
}

#[test]
fn white_light_gives_back_the_map_color_at_its_center() {
    let mut scene = night();
    add_light(&mut scene, (2.0, 2.5), (4.0, 0.5));
    let tile = scene.whole();
    assert_eq!(pixel(&tile, 40, 50), opaque(WHITE));
    // Cheia até 2 células do centro, a 3 está na metade da queda.
    let [halfway, ..] = pixel(&tile, 100, 50);
    assert!((110..=140).contains(&halfway), "{halfway}");
}

#[test]
fn ambient_darkness_is_not_capped_like_in_the_editor() {
    let mut scene = night();
    scene.map.set_lighting(LightingSettings {
        enabled: true,
        ambient: ambient(Color::rgb(0, 0, 0), 0.9),
    });
    let [red, ..] = pixel(&scene.whole(), 100, 50);
    assert!((25..=26).contains(&red), "{red}");
}

#[test]
fn a_wall_casts_shadow_and_a_window_lets_the_light_through() {
    let mut scene = night();
    add_light(&mut scene, (1.5, 2.5), (6.0, 0.5));
    add_wall(&mut scene, Vec::new());
    assert_eq!(pixel(&scene.whole(), 90, 50), BLACK);
    let layer = scene.map.layer_mut(LayerId::SECOND).unwrap();
    layer.walls_mut().unwrap().clear();
    add_wall(&mut scene, vec![window()]);
    let tile = scene.whole();
    assert!(pixel(&tile, 90, 50)[0] > 100, "{:?}", pixel(&tile, 90, 50));
    assert_eq!(pixel(&tile, 90, 5), BLACK);
}

#[test]
fn wall_of_an_unchosen_layer_casts_no_shadow() {
    let mut scene = night();
    add_light(&mut scene, (1.5, 2.5), (6.0, 0.5));
    add_wall(&mut scene, Vec::new());
    scene.layers = vec![LayerId::FIRST, LayerId::FOURTH];
    assert!(pixel(&scene.whole(), 90, 50)[0] > 100);
}

#[test]
fn unchosen_lighting_layer_does_not_light() {
    let mut scene = night();
    add_light(&mut scene, (2.0, 2.5), (4.0, 0.5));
    scene.layers = vec![LayerId::FIRST];
    assert_eq!(pixel(&scene.whole(), 40, 50), BLACK);
}

#[test]
fn magic_darkness_puts_the_light_out() {
    let mut scene = night();
    add_light(&mut scene, (2.0, 2.5), (4.0, 0.5));
    add_area(
        &mut scene,
        1,
        rect(1.0, 1.0, 3.0, 4.0),
        AreaEffect::MagicDarkness,
    );
    let tile = scene.whole();
    assert_eq!(pixel(&tile, 40, 50), BLACK);
    assert_eq!(pixel(&tile, 70, 50), opaque(WHITE));
}

#[test]
fn ambient_area_changes_the_base_inside_it_by_the_layer_opacity() {
    let mut scene = night();
    let day = AreaEffect::Ambient(ambient(WHITE, 1.0));
    add_area(&mut scene, 1, rect(0.0, 0.0, 2.0, 5.0), day);
    assert_eq!(pixel(&scene.whole(), 20, 50), opaque(WHITE));
    assert_eq!(pixel(&scene.whole(), 60, 50), BLACK);
    let layer = scene.map.layer_mut(LayerId::FOURTH).unwrap();
    layer.set_opacity(Opacity::new(0.5).unwrap());
    let [half, ..] = pixel(&scene.whole(), 20, 50);
    assert!((127..=128).contains(&half), "{half}");
}

#[test]
fn lit_area_shines_from_its_border_up_to_the_radius() {
    let mut scene = night();
    let torches = AreaEffect::Light(source((2.0, 0.5)));
    add_area(&mut scene, 1, rect(1.0, 1.0, 3.0, 4.0), torches);
    let tile = scene.whole();
    assert_eq!(pixel(&tile, 40, 50), opaque(WHITE));
    // A 1,5 célula do contorno: na queda.
    let [fading, ..] = pixel(&tile, 90, 50);
    assert!((20..=235).contains(&fading), "{fading}");
    assert_eq!(pixel(&tile, 130, 50), BLACK);
}

#[test]
fn lit_area_does_not_pass_a_wall() {
    let mut scene = night();
    let torches = AreaEffect::Light(source((3.0, 0.5)));
    add_area(&mut scene, 1, rect(1.0, 1.0, 2.5, 4.0), torches);
    add_wall(&mut scene, Vec::new());
    let tile = scene.whole();
    assert!(pixel(&tile, 54, 50)[0] > 200, "{:?}", pixel(&tile, 54, 50));
    assert_eq!(pixel(&tile, 70, 50), BLACK);
}

#[test]
fn grid_is_not_darkened() {
    let mut scene = night();
    let mut json = serde_json::to_value(&scene.map).unwrap();
    json["grid"] = serde_json::to_value(GridSettings {
        color: WHITE,
        opacity: Opacity::new(1.0).unwrap(),
        thickness: GridThickness::new(0.1).unwrap(),
        style: GridLineStyle::Line,
        visible: true,
    })
    .unwrap();
    scene.map = serde_json::from_value::<MapDocument>(json).unwrap();
    scene.grid = true;
    let tile = scene.whole();
    assert_eq!(pixel(&tile, 20, 10), opaque(WHITE), "a linha");
    assert_eq!(pixel(&tile, 30, 10), BLACK, "o miolo da célula");
}

/// Luz, área clara, área acesa de queda larga e escuridão, tudo cruzando as
/// emendas.
fn busy_night() -> Scene {
    let mut scene = night();
    add_light(&mut scene, (4.3, 2.2), (5.0, 0.8));
    add_wall(&mut scene, vec![window()]);
    let torches = AreaEffect::Light(source((4.0, 1.0)));
    add_area(&mut scene, 1, rect(5.1, 1.2, 7.4, 3.9), torches);
    let dusk = AreaEffect::Ambient(ambient(Color::rgb(60, 30, 90), 0.7));
    add_area(&mut scene, 2, rect(0.2, 0.3, 2.7, 3.1), dusk);
    let ellipse = ShapeGeometry::ellipse(point(6.4, 3.3), 1.1, 0.9).unwrap();
    add_area(&mut scene, 3, ellipse, AreaEffect::MagicDarkness);
    scene
}

#[test]
fn light_across_tile_seams_is_the_same_as_in_one_piece() {
    let scene = busy_night();
    let whole = scene.whole();
    let (width, height) = (whole.width(), whole.height());
    let tops = (0..height).step_by(64);
    let corners = tops.flat_map(|top| (0..width).step_by(64).map(move |left| (left, top)));
    for (left, top) in corners {
        let part = scene.tile(TileRect {
            x: left,
            y: top,
            width: 64.min(width - left),
            height: 64.min(height - top),
        });
        assert_same_pixels(&whole, &part, (left, top));
    }
}

#[test]
fn the_scene_is_computed_once_per_export_and_again_for_other_layers() {
    let mut scene = night();
    add_light(&mut scene, (2.0, 2.5), (4.0, 0.5));
    let mut cache = AssetCache::new(&scene.assets);
    let first = cache.scene.scene_of(&scene.view()).unwrap();
    let again = cache.scene.scene_of(&scene.view()).unwrap();
    assert!(Rc::ptr_eq(&first, &again));
    let chosen = [LayerId::FIRST];
    let fewer = RenderView {
        layers: &chosen,
        ..scene.view()
    };
    let other = cache.scene.scene_of(&fewer).unwrap();
    assert!(other.lights.is_empty() && !first.lights.is_empty());
}
