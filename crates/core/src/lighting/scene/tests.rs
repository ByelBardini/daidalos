use uuid::Uuid;

use super::{LightScene, light_scene};
use crate::document::{
    Ambient, AreaEffect, AreaId, Color, Darkness, Layer, LayerId, LayerName, LightArea, LightId,
    LightSource, LightingSettings, MapDocument, Opacity, PlacedObject, PointLight,
};
use crate::geometry::{ShapeGeometry, WorldRect};
use crate::lighting::test_support::{crate_box, map_with, point, wall};
use crate::lighting::{LightBlockers, visibility_polygon};

const WHITE: Color = Color::rgb(255, 255, 255);
const BASE: Color = Color::rgb(200, 100, 0);

fn ambient(color: Color, darkness: f32) -> Ambient {
    Ambient {
        color,
        darkness: Darkness::new(darkness).unwrap(),
    }
}

fn lit(mut map: MapDocument, around: Ambient) -> MapDocument {
    map.set_lighting(LightingSettings {
        enabled: true,
        ambient: around,
    });
    map
}

fn rect(side: f32) -> ShapeGeometry {
    let corners = WorldRect::from_corners(point(0.0, 0.0), point(side, side));
    ShapeGeometry::rect(corners).unwrap()
}

fn area(id: u128, side: f32, effect: AreaEffect) -> LightArea {
    LightArea {
        id: AreaId::from_uuid(Uuid::from_u128(id)),
        geometry: rect(side),
        effect,
    }
}

fn torch(id: u128, x: f32) -> PointLight {
    PointLight {
        id: LightId::from_uuid(Uuid::from_u128(id)),
        position: point(x, 0.0),
        source: LightSource::DEFAULT,
    }
}

fn lighting_layer(id: u128, lights: Vec<PointLight>, areas: Vec<LightArea>) -> Layer {
    let name = LayerName::new("Iluminação").unwrap();
    let mut layer = Layer::lighting_layer(LayerId::from_uuid(Uuid::from_u128(id)), name);
    *layer.lights_mut().unwrap() = lights;
    *layer.areas_mut().unwrap() = areas;
    layer
}

fn with_layers(layers: Vec<Layer>) -> MapDocument {
    let mut map = lit(map_with(Vec::new(), Vec::new()), Ambient::default());
    map.layers_mut().extend(layers);
    map
}

fn lamp() -> PlacedObject {
    PlacedObject {
        light: Some(LightSource::DEFAULT),
        ..crate_box((3.0, 2.0), (1.0, 1.0), 0.0)
    }
}

fn scene(map: &MapDocument) -> LightScene {
    light_scene(map).unwrap()
}

fn half() -> Opacity {
    Opacity::new(0.5).unwrap()
}

#[test]
fn disabled_lighting_has_no_scene() {
    let mut map = with_layers(vec![lighting_layer(9, vec![torch(1, 0.0)], Vec::new())]);
    map.set_lighting(LightingSettings::default());
    assert_eq!(light_scene(&map), None);
}

#[test]
fn base_color_goes_from_white_to_the_ambient_color_with_darkness() {
    for (darkness, expected) in [(0.0, WHITE), (1.0, BASE), (0.5, Color::rgb(228, 178, 128))] {
        let map = lit(map_with(Vec::new(), Vec::new()), ambient(BASE, darkness));
        assert_eq!(scene(&map).base, expected, "darkness {darkness}");
    }
}

#[test]
fn ambient_areas_follow_the_layer_order_bottom_up() {
    let paint = |side| AreaEffect::Ambient(ambient(BASE, side));
    let map = with_layers(vec![
        lighting_layer(
            9,
            Vec::new(),
            vec![area(1, 1.0, paint(1.0)), area(2, 2.0, paint(0.0))],
        ),
        lighting_layer(10, Vec::new(), vec![area(3, 3.0, paint(1.0))]),
    ]);
    let seen: Vec<_> = scene(&map)
        .areas
        .into_iter()
        .map(|a| (a.geometry, a.color))
        .collect();
    assert_eq!(
        seen,
        [(rect(1.0), BASE), (rect(2.0), WHITE), (rect(3.0), BASE)]
    );
}

#[test]
fn magic_darkness_is_listed_apart_from_the_ambient_areas() {
    let areas = vec![area(1, 2.0, AreaEffect::MagicDarkness)];
    let scene = scene(&with_layers(vec![lighting_layer(9, Vec::new(), areas)]));
    assert_eq!(scene.areas, []);
    assert_eq!(scene.darkness.len(), 1);
    assert_eq!(scene.darkness[0].geometry, rect(2.0));
    assert_eq!(scene.darkness[0].strength.get(), 1.0);
}

#[test]
fn point_light_carries_its_source_and_visibility_polygon() {
    let mut map = with_layers(vec![lighting_layer(9, vec![torch(1, 0.0)], Vec::new())]);
    *map.layers_mut()[0].walls_mut().unwrap() = vec![wall(1, &[(1.0, -2.0), (1.0, 2.0)], vec![])];
    let light = scene(&map).lights.remove(0);
    let source = LightSource::DEFAULT;
    assert_eq!(light.position, point(0.0, 0.0));
    assert_eq!(
        (light.color, light.radius, light.softness),
        (source.color, source.radius, source.softness)
    );
    assert_eq!(light.strength.get(), source.intensity.get());
    let blockers = LightBlockers::from_document(&map);
    let expected = visibility_polygon(point(0.0, 0.0), source.radius, &blockers);
    assert_eq!(light.polygon, expected);
    assert_ne!(light.polygon.len(), 4, "the wall must shape the polygon");
}

#[test]
fn lit_object_emits_from_its_center_and_unlit_object_does_not() {
    let dark = crate_box((8.0, 8.0), (1.0, 1.0), 0.0);
    let map = lit(map_with(Vec::new(), vec![lamp(), dark]), Ambient::default());
    let lights = scene(&map).lights;
    assert_eq!(lights.len(), 1);
    assert_eq!(lights[0].position, point(3.0, 2.0));
    assert_eq!(lights[0].polygon.len(), 4, "its own box does not block it");
}

#[test]
fn hidden_layers_contribute_nothing() {
    let areas = vec![
        area(1, 1.0, AreaEffect::MagicDarkness),
        area(2, 1.0, AreaEffect::Ambient(Ambient::default())),
    ];
    let mut map = with_layers(vec![lighting_layer(9, vec![torch(1, 0.0)], areas)]);
    *map.layers_mut()[1].objects_mut().unwrap() = vec![lamp()];
    map.layers_mut()
        .iter_mut()
        .for_each(|layer| layer.set_visible(false));
    let scene = scene(&map);
    assert!(scene.lights.is_empty() && scene.areas.is_empty() && scene.darkness.is_empty());
}

#[test]
fn lighting_layer_opacity_scales_lights_and_areas() {
    let areas = vec![
        area(1, 1.0, AreaEffect::MagicDarkness),
        area(2, 1.0, AreaEffect::Ambient(ambient(BASE, 1.0))),
    ];
    let mut layer = lighting_layer(9, vec![torch(1, 0.0)], areas);
    layer.set_opacity(half());
    let scene = scene(&with_layers(vec![layer]));
    assert_eq!(scene.lights[0].strength.get(), 0.45);
    assert_eq!(scene.areas[0].strength, half());
    assert_eq!(scene.areas[0].color, BASE);
    assert_eq!(scene.darkness[0].strength, half());
}

#[test]
fn fully_transparent_lighting_layer_is_left_out() {
    let areas = vec![
        area(1, 1.0, AreaEffect::MagicDarkness),
        area(2, 1.0, AreaEffect::Ambient(Ambient::default())),
    ];
    let mut layer = lighting_layer(9, vec![torch(1, 0.0)], areas);
    layer.set_opacity(Opacity::new(0.0).unwrap());
    let scene = scene(&with_layers(vec![layer]));
    assert!(scene.lights.is_empty() && scene.areas.is_empty() && scene.darkness.is_empty());
}

#[test]
fn objects_layer_opacity_does_not_change_the_light() {
    let mut map = lit(map_with(Vec::new(), vec![lamp()]), Ambient::default());
    map.layers_mut()[1].set_opacity(Opacity::new(0.0).unwrap());
    let lights = scene(&map).lights;
    assert_eq!(
        lights[0].strength.get(),
        LightSource::DEFAULT.intensity.get()
    );
}

#[test]
fn a_light_area_is_a_source_with_its_reach_scaled_by_the_layer() {
    let light = AreaEffect::Light(LightSource::DEFAULT);
    let mut layer = lighting_layer(1, Vec::new(), vec![area(1, 2.0, light)]);
    layer.set_opacity(half());
    let scene = scene(&with_layers(vec![layer]));
    assert!(scene.areas.is_empty() && scene.darkness.is_empty() && scene.lights.is_empty());
    let glow = &scene.glows[0];
    assert_eq!(glow.geometry, rect(2.0));
    assert_eq!(glow.radius, LightSource::DEFAULT.radius);
    assert!((glow.strength.get() - 0.45).abs() < 1e-6);
    let farthest = glow.reach.iter().flatten().map(|point| point.x());
    assert!(farthest.fold(0.0, f32::max) > 5.0, "{:?}", glow.reach);
}

#[test]
fn a_wall_keeps_the_light_of_an_area_on_its_side() {
    let light = AreaEffect::Light(LightSource::DEFAULT);
    let mut map = lit(
        map_with(
            vec![wall(1, &[(2.0, -20.0), (2.0, 20.0)], Vec::new())],
            Vec::new(),
        ),
        Ambient::default(),
    );
    let layer = lighting_layer(9, Vec::new(), vec![area(1, 2.0, light)]);
    map.layers_mut().push(layer);
    let glow = &scene(&map).glows[0];
    let farthest = glow.reach.iter().flatten().map(|point| point.x());
    assert!(farthest.fold(0.0, f32::max) <= 2.001, "{:?}", glow.reach);
}
