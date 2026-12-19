use std::rc::Rc;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    Ambient, AreaEffect, AreaId, Color, Darkness, DocumentName, GridSettings, LayerId, LightArea,
    LightId, LightSource, LightingSettings, MapDocument, ObjectAssetId, ObjectId, ObjectRef,
    ObjectScale, ObjectSize, Opacity, PlacedObject, PointLight, Rotation,
};
use daidalos_core::geometry::{PixelsPerCell, ShapeGeometry, WorldPoint, WorldRect};
use dioxus::prelude::*;
use uuid::Uuid;

use super::LightSceneCache;
use crate::editor::camera::{Camera, ViewportSize};
use crate::editor::viewport::{Viewport, ViewportProps};

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).expect("finite")
}

fn lit(mut map: MapDocument) -> MapDocument {
    let settings = LightingSettings {
        enabled: true,
        ambient: Ambient::default(),
    };
    apply(&mut map, EditCommand::SetLighting { settings });
    map
}

fn apply(map: &mut MapDocument, command: EditCommand) {
    command.apply(map).expect("the command fits the test map");
}

fn new_map() -> MapDocument {
    MapDocument::new(DocumentName::new("Cripta").expect("valid name"))
}

fn light(n: u128, x: f32, y: f32) -> PointLight {
    PointLight {
        id: LightId::from_uuid(Uuid::from_u128(n)),
        position: point(x, y),
        source: LightSource::DEFAULT,
    }
}

fn with_lights(mut map: MapDocument, lights: Vec<PointLight>) -> MapDocument {
    let layer = LayerId::FOURTH;
    apply(&mut map, EditCommand::AddLights { layer, lights });
    map
}

fn area(n: u128, from: f32, to: f32, effect: AreaEffect) -> LightArea {
    let corners = WorldRect::from_corners(point(from, from), point(to, to));
    LightArea {
        id: AreaId::from_uuid(Uuid::from_u128(n)),
        geometry: ShapeGeometry::rect(corners).expect("has an area"),
        effect,
    }
}

fn with_areas(mut map: MapDocument, areas: Vec<LightArea>) -> MapDocument {
    let layer = LayerId::FOURTH;
    apply(&mut map, EditCommand::AddAreas { layer, areas });
    map
}

fn bright() -> AreaEffect {
    AreaEffect::Ambient(Ambient {
        color: Color::rgb(0, 0, 0),
        darkness: Darkness::new(0.0).expect("in range"),
    })
}

fn barrel() -> PlacedObject {
    PlacedObject {
        id: ObjectId::from_uuid(Uuid::from_u128(40)),
        asset: ObjectRef::Builtin {
            id: ObjectAssetId::new("barril").expect("valid id"),
        },
        position: point(2.0, 2.0),
        size: ObjectSize::new(1.0, 1.0).expect("valid size"),
        rotation: Rotation::default(),
        scale: ObjectScale::DEFAULT,
        flip_x: false,
        flip_y: false,
        light: None,
        blocks_light: false,
        tint: None,
        group: None,
    }
}

fn with_object(mut map: MapDocument, object: PlacedObject) -> MapDocument {
    let command = EditCommand::AddObjects {
        layer: LayerId::THIRD,
        objects: vec![object],
    };
    apply(&mut map, command);
    map
}

fn render_from(origin_x: f32, map: MapDocument) -> String {
    let zoom = PixelsPerCell::new(70.0).expect("in range");
    let props = ViewportProps::builder()
        .camera(Camera::new(point(origin_x, 0.0), zoom))
        .size(ViewportSize::new(956.0, 718.0).expect("valid size"))
        .grid(GridSettings::default())
        .document(Some(Rc::new(map)))
        .build();
    let mut dom = VirtualDom::new_with_props(Viewport, props);
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

fn render(map: MapDocument) -> String {
    render_from(0.0, map)
}

fn index_of(html: &str, needle: &str) -> usize {
    let found = html.find(needle);
    assert!(found.is_some(), "{needle} is missing in {html}");
    found.unwrap_or_default()
}

/// Os pares `x,y` do primeiro polígono de luz.
fn light_points(html: &str) -> Vec<(f32, f32)> {
    let start = index_of(html, "points=\"") + "points=\"".len();
    let length = html[start..].find('"').expect("closed attribute");
    html[start..start + length]
        .split(' ')
        .map(|pair| {
            let (x, y) = pair.split_once(',').expect("x,y pair");
            (x.parse().expect("number"), y.parse().expect("number"))
        })
        .collect()
}

#[test]
fn map_with_lighting_off_has_no_light_group() {
    let html = render(with_lights(new_map(), vec![light(1, 2.0, 2.0)]));
    assert!(!html.contains("class=\"lighting\""), "{html}");
    assert!(!html.contains("radialGradient"), "{html}");
}

#[test]
fn light_group_multiplies_the_map_with_the_editor_darkness_ceiling() {
    let html = render(lit(new_map()));
    let group = "<g class=\"lighting\" style=\"mix-blend-mode:multiply;isolation:isolate\" \
                 opacity=\"0.85\">";
    assert!(html.contains(group), "{html}");
}

#[test]
fn light_group_sits_above_the_layers_and_below_the_grid() {
    let html = render(lit(with_object(new_map(), barrel())));
    let lighting = index_of(&html, "class=\"lighting\"");
    assert!(index_of(&html, "class=\"map-layer\"") < lighting, "{html}");
    assert!(lighting < index_of(&html, "viewport-grid"), "{html}");
}

#[test]
fn base_is_the_ambient_multiplier_over_the_whole_view() {
    let html = render(lit(new_map()));
    let base = "<rect class=\"lighting-base\" width=\"100%\" height=\"100%\" fill=\"#5f6679\"";
    assert!(html.contains(base), "{html}");
}

#[test]
fn composition_goes_base_areas_lights_darkness() {
    let areas = vec![
        area(1, 1.0, 3.0, AreaEffect::MagicDarkness),
        area(2, 2.0, 4.0, bright()),
    ];
    let map = with_areas(with_lights(new_map(), vec![light(1, 5.0, 5.0)]), areas);
    let html = render(lit(map));
    let order = [
        "lighting-base",
        "lighting-area",
        "lighting-light",
        "lighting-darkness",
    ]
    .map(|class| index_of(&html, class));
    assert!(order.is_sorted(), "{order:?} {html}");
}

#[test]
fn area_is_drawn_in_screen_pixels_with_its_color() {
    let html = render(lit(with_areas(
        new_map(),
        vec![area(1, 1.0, 3.0, bright())],
    )));
    let drawn = "<rect class=\"lighting-area\" x=\"70\" y=\"70\" width=\"140\" height=\"140\" \
                 fill=\"#ffffff\" fill-opacity=\"1\"";
    assert!(html.contains(drawn), "{html}");
}

#[test]
fn darkness_is_black_with_the_layer_opacity() {
    let dark = vec![area(1, 1.0, 3.0, AreaEffect::MagicDarkness)];
    let mut map = with_areas(new_map(), dark);
    let half = EditCommand::SetLayerOpacity {
        id: LayerId::FOURTH,
        opacity: Opacity::new(0.5).expect("in range"),
    };
    apply(&mut map, half);
    let html = render(lit(map));
    assert!(
        html.contains("fill=\"#000000\" fill-opacity=\"0.5\""),
        "{html}"
    );
}

#[test]
fn light_falls_off_from_its_full_strength_point_to_the_radius() {
    let html = render(lit(with_lights(new_map(), vec![light(1, 5.0, 4.0)])));
    let gradient = "<radialGradient id=\"lighting-light-0\" gradientUnits=\"userSpaceOnUse\" \
                    cx=\"350\" cy=\"280\" r=\"280\">";
    assert!(html.contains(gradient), "{html}");
    let stop = |offset: &str, opacity: &str| {
        format!("<stop offset=\"{offset}\" stop-color=\"#ffd9a0\" stop-opacity=\"{opacity}\"")
    };
    let full = index_of(&html, &stop("0", "0.9"));
    let edge = index_of(&html, &stop("0.5", "0.9"));
    assert!(
        full < edge && edge < index_of(&html, &stop("1", "0")),
        "{html}"
    );
}

#[test]
fn light_is_screened_inside_its_visibility_polygon() {
    let html = render(lit(with_lights(new_map(), vec![light(1, 5.0, 4.0)])));
    assert!(html.contains("fill=\"url(#lighting-light-0)\""), "{html}");
    assert!(html.contains("style=\"mix-blend-mode:screen\""), "{html}");
    assert!(light_points(&html).len() >= 3, "{html}");
}

#[test]
fn each_light_has_its_own_gradient() {
    let lights = vec![light(1, 2.0, 2.0), light(2, 8.0, 2.0)];
    let html = render(lit(with_lights(new_map(), lights)));
    assert!(html.contains("url(#lighting-light-0)"), "{html}");
    assert!(html.contains("url(#lighting-light-1)"), "{html}");
}

#[test]
fn lit_object_shines_too() {
    let torch = PlacedObject {
        light: Some(LightSource::DEFAULT),
        ..barrel()
    };
    let html = render(lit(with_object(new_map(), torch)));
    assert!(html.contains("lighting-light"), "{html}");
}

#[test]
fn light_out_of_the_view_is_not_drawn() {
    let html = render(lit(with_lights(new_map(), vec![light(1, 100.0, 2.0)])));
    assert!(!html.contains("radialGradient"), "{html}");
    assert!(!html.contains("lighting-light"), "{html}");
}

#[test]
fn light_whose_radius_reaches_the_view_is_drawn() {
    let html = render(lit(with_lights(new_map(), vec![light(1, -3.0, 2.0)])));
    assert!(html.contains("lighting-light"), "{html}");
}

#[test]
fn area_out_of_the_view_is_not_drawn() {
    let far = vec![area(1, 100.0, 102.0, bright())];
    let html = render(lit(with_areas(new_map(), far)));
    assert!(!html.contains("lighting-area"), "{html}");
}

#[test]
fn pan_moves_the_light_polygon_without_changing_it_in_the_world() {
    let map = lit(with_lights(new_map(), vec![light(1, 5.0, 4.0)]));
    let still = light_points(&render_from(0.0, map.clone()));
    let panned = light_points(&render_from(1.0, map));
    let shifted: Vec<(f32, f32)> = still.iter().map(|(x, y)| (x - 70.0, *y)).collect();
    assert_eq!(panned.len(), shifted.len());
    let close = panned
        .iter()
        .zip(&shifted)
        .all(|(a, b)| (a.0 - b.0).abs() < 0.15 && (a.1 - b.1).abs() < 0.15);
    assert!(close, "{panned:?} {shifted:?}");
}

#[test]
fn equal_document_reuses_the_computed_scene() {
    let cache = LightSceneCache::default();
    let map = lit(with_lights(new_map(), vec![light(1, 5.0, 4.0)]));
    let first = cache.scene_of(&Rc::new(map.clone())).expect("lit");
    let again = cache.scene_of(&Rc::new(map)).expect("lit");
    assert!(Rc::ptr_eq(&first, &again));
}

#[test]
fn changed_document_computes_a_new_scene() {
    let cache = LightSceneCache::default();
    let map = lit(new_map());
    let first = cache.scene_of(&Rc::new(map.clone())).expect("lit");
    let changed = with_lights(map, vec![light(1, 5.0, 4.0)]);
    let second = cache.scene_of(&Rc::new(changed)).expect("lit");
    assert_eq!((first.lights.len(), second.lights.len()), (0, 1));
}

#[test]
fn a_light_area_shines_past_its_edge_and_stays_inside_its_reach() {
    let effect = AreaEffect::Light(LightSource::DEFAULT);
    let html = render(with_areas(lit(new_map()), vec![area(1, 1.0, 3.0, effect)]));
    assert!(html.contains("class=\"lighting-glow\""), "{html}");
    // Raio 4 e suavidade 0,5 a 70 px: contorno até 3 células, desvio de 0,5.
    assert!(html.contains("stroke-width=\"420\""), "{html}");
    assert!(html.contains("stdDeviation=\"35\""), "{html}");
    assert!(
        html.contains("clip-path=\"url(#lighting-reach-0)\""),
        "{html}"
    );
    assert!(html.contains("opacity=\"0.9\""), "{html}");
}

#[test]
fn a_light_area_with_a_hard_edge_has_no_filter() {
    let mut glow = LightSource::DEFAULT;
    glow.softness = daidalos_core::document::LightSoftness::new(0.0).expect("in range");
    let effect = AreaEffect::Light(glow);
    let html = render(with_areas(lit(new_map()), vec![area(1, 1.0, 3.0, effect)]));
    assert!(html.contains("class=\"lighting-glow\""), "{html}");
    assert!(!html.contains("stdDeviation"), "{html}");
}
