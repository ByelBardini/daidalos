use super::*;
use crate::document::{
    Ambient, AreaEffect, AreaId, LightArea, LightId, LightSource, LightingSettings, PointLight,
};

const SCHEMA_6_JSON: &str = r##"{"schema_version":6,"name":"Cripta do Rei Afogado","grid":{"color":"#000000","opacity":0.25,"thickness":0.02,"style":"line","visible":true},"background":"#d9cfb8","layers":[{"id":"00000000-0000-7000-8000-000000000003","name":"Objetos","visible":true,"locked":false,"opacity":1.0,"content":{"kind":"objects","objects":[{"id":"00000000-0000-0000-0000-000000000001","asset":{"kind":"builtin","id":"barril"},"position":[3.0,3.0],"size":{"width":2.0,"height":1.0},"rotation":0.0,"scale":1.0,"flip_x":false,"flip_y":false}]}}]}"##;

fn torch(id: u128, x: f32, y: f32) -> PointLight {
    PointLight {
        id: LightId::from_uuid(Uuid::from_u128(id)),
        position: point(x, y),
        source: LightSource::DEFAULT,
    }
}

fn dark(id: u128, from: (f32, f32), to: (f32, f32)) -> LightArea {
    let corners = WorldRect::from_corners(point(from.0, from.1), point(to.0, to.1));
    LightArea {
        id: AreaId::from_uuid(Uuid::from_u128(id)),
        geometry: ShapeGeometry::rect(corners).unwrap(),
        effect: AreaEffect::MagicDarkness,
    }
}

fn lighting_layer(id: u128, lights: Vec<PointLight>, areas: Vec<LightArea>) -> Layer {
    let mut layer = Layer::lighting_layer(
        LayerId::from_uuid(Uuid::from_u128(id)),
        LayerName::new("Iluminação").unwrap(),
    );
    *layer.lights_mut().unwrap() = lights;
    *layer.areas_mut().unwrap() = areas;
    layer
}

#[test]
fn new_document_lighting_is_off_with_the_night_ambient() {
    let expected = LightingSettings {
        enabled: false,
        ambient: Ambient::default(),
    };
    assert_eq!(crypt().lighting(), expected);
}

#[test]
fn schema_6_opens_as_schema_11_switched_off_without_gaining_a_layer() {
    let migrated = read(SCHEMA_6_JSON).unwrap();
    assert_eq!(migrated.schema_version().get(), 11);
    assert!(!migrated.lighting().enabled);
    assert_eq!(migrated.layers().len(), 1);
    let barrel = &migrated.layers()[0].objects()[0];
    assert_eq!((barrel.light, barrel.blocks_light), (None, false));
}

#[test]
fn schema_12_is_refused_citing_it() {
    let json = SCHEMA_6_JSON.replace(r#""schema_version":6"#, r#""schema_version":12"#);
    let refused = read(&json).unwrap_err().to_string();
    assert!(refused.contains("must be <= 11, got 12"), "{refused}");
}

#[test]
fn document_with_lights_areas_and_lighting_on_round_trips() {
    let layer = lighting_layer(
        1,
        vec![torch(1, 2.0, 2.0)],
        vec![dark(1, (0.0, 0.0), (4.0, 4.0))],
    );
    let mut map = crypt_with(vec![layer]);
    let mut settings = map.lighting();
    settings.enabled = true;
    map.set_lighting(settings);
    let json = serde_json::to_string(&map).unwrap();
    assert!(json.contains(r#""kind":"lighting","lights":[{"#), "{json}");
    assert_eq!(read(&json).unwrap(), map);
}

#[test]
fn light_id_repeated_across_layers_is_refused() {
    let map = crypt_with(vec![
        lighting_layer(1, vec![torch(9, 0.0, 0.0)], Vec::new()),
        lighting_layer(2, vec![torch(9, 5.0, 5.0)], Vec::new()),
    ]);
    let refused = read(&serde_json::to_string(&map).unwrap()).unwrap_err();
    let id = LightId::from_uuid(Uuid::from_u128(9));
    let expected = format!("map document has duplicate light id {id}");
    assert!(refused.to_string().contains(&expected), "{refused}");
}

#[test]
fn area_id_repeated_in_a_layer_is_refused() {
    let area = dark(9, (0.0, 0.0), (1.0, 1.0));
    let map = crypt_with(vec![lighting_layer(
        1,
        Vec::new(),
        vec![area.clone(), area],
    )]);
    let refused = read(&serde_json::to_string(&map).unwrap()).unwrap_err();
    let id = AreaId::from_uuid(Uuid::from_u128(9));
    let expected = format!("map document has duplicate light area id {id}");
    assert!(refused.to_string().contains(&expected), "{refused}");
}

#[test]
fn content_bounds_includes_light_positions_and_area_boxes() {
    let areas = vec![dark(1, (1.0, 2.0), (4.0, 6.0))];
    let map = crypt_with(vec![lighting_layer(1, vec![torch(1, 20.0, 1.0)], areas)]);
    let expected = WorldRect::from_corners(point(1.0, 1.0), point(20.0, 6.0));
    assert_eq!(map.content_bounds(), Some(expected));
}

#[test]
fn content_bounds_skips_a_hidden_lighting_layer() {
    let mut hidden = lighting_layer(1, vec![torch(1, 20.0, 1.0)], Vec::new());
    hidden.set_visible(false);
    assert_eq!(crypt_with(vec![hidden]).content_bounds(), None);
}
