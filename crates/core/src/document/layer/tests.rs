use uuid::Uuid;

use super::*;
use crate::document::{Color, Paint, ShapeId};
use crate::geometry::{ShapeGeometry, WorldPoint};

fn floor() -> Layer {
    Layer::floor(LayerId::FIRST, LayerName::new("Chão").unwrap())
}

fn dot(id: u128) -> AreaFill {
    let circle = ShapeGeometry::ellipse(WorldPoint::new(0.0, 0.0).unwrap(), 1.0, 1.0).unwrap();
    AreaFill::new(
        ShapeId::from_uuid(Uuid::from_u128(id)),
        circle,
        Some(Paint::Solid(Color::rgb(0, 0, 0))),
        None,
    )
}

#[test]
fn blank_layer_name_refuses_with_length_zero() {
    let refused = LayerName::new("   ").unwrap_err();
    assert_eq!(refused, LayerNameError::Length { length: 0 });
    assert_eq!(
        refused.to_string(),
        "layer name must have 1..=80 characters after trimming, got 0"
    );
}

#[test]
fn layer_name_of_81_chars_refuses_citing_81() {
    let refused = LayerName::new(&"a".repeat(81)).unwrap_err();
    assert_eq!(refused, LayerNameError::Length { length: 81 });
    assert!(refused.to_string().ends_with("got 81"), "{refused}");
}

#[test]
fn layer_name_trims_the_ends() {
    assert_eq!(
        LayerName::new("  Água do poço ").unwrap().as_str(),
        "Água do poço"
    );
}

#[test]
fn new_floor_is_visible_unlocked_opaque_and_empty() {
    let layer = floor();
    assert_eq!(layer.id(), LayerId::FIRST);
    assert_eq!(layer.name().as_str(), "Chão");
    assert!(layer.visible());
    assert!(!layer.locked());
    assert_eq!(layer.opacity().get(), 1.0);
    assert_eq!(layer.shapes(), []);
}

#[test]
fn first_floor_is_the_valid_chao_layer_with_the_fixed_id() {
    assert_eq!(Layer::first_floor(), floor());
}

#[test]
fn floor_serializes_with_kind_tag() {
    let json = serde_json::to_string(&floor()).unwrap();
    assert_eq!(
        json,
        r#"{"id":"00000000-0000-7000-8000-000000000001","name":"Chão","visible":true,"locked":false,"opacity":1.0,"content":{"kind":"floor","shapes":[]}}"#
    );
    assert_eq!(serde_json::from_str::<Layer>(&json).unwrap(), floor());
}

#[test]
fn unknown_layer_kind_is_refused() {
    let json = serde_json::to_string(&floor())
        .unwrap()
        .replace(r#""kind":"floor""#, r#""kind":"lights""#);
    let refused = serde_json::from_str::<Layer>(&json).unwrap_err();
    assert!(refused.to_string().contains("lights"), "{refused}");
}

fn walls() -> Layer {
    Layer::walls_layer(LayerId::SECOND, LayerName::new("Paredes").unwrap())
}

#[test]
fn new_walls_layer_is_visible_unlocked_opaque_and_empty() {
    let layer = walls();
    assert_eq!(layer.id(), LayerId::SECOND);
    assert!(layer.visible() && !layer.locked());
    assert_eq!(layer.opacity().get(), 1.0);
    assert_eq!(layer.walls(), []);
    assert_eq!(layer.shapes(), []);
    assert_eq!(floor().walls(), []);
}

#[test]
fn walls_layer_serializes_with_kind_walls_and_reads_back() {
    let json = serde_json::to_string(&walls()).unwrap();
    assert_eq!(
        json,
        r#"{"id":"00000000-0000-7000-8000-000000000002","name":"Paredes","visible":true,"locked":false,"opacity":1.0,"content":{"kind":"walls","walls":[]}}"#
    );
    assert_eq!(serde_json::from_str::<Layer>(&json).unwrap(), walls());
}

#[test]
fn first_walls_is_the_paredes_layer_with_the_second_id() {
    assert_eq!(Layer::first_walls(), walls());
}

#[test]
fn walls_mut_reaches_only_a_walls_layer() {
    assert!(floor().walls_mut().is_none());
    assert_eq!(walls().walls_mut(), Some(&mut Vec::new()));
}

#[test]
fn shapes_mut_on_a_walls_layer_is_an_empty_scratch_that_stays_out_of_the_json() {
    let mut layer = walls();
    assert_eq!(layer.shapes_mut().as_slice(), []);
    assert_eq!(
        serde_json::to_string(&layer)
            .unwrap()
            .matches("shapes")
            .count(),
        0
    );
}

fn objects() -> Layer {
    Layer::objects_layer(LayerId::THIRD, LayerName::new("Objetos").unwrap())
}

#[test]
fn new_objects_layer_is_visible_unlocked_opaque_and_empty() {
    let layer = objects();
    assert_eq!(layer.id(), LayerId::THIRD);
    assert!(layer.visible() && !layer.locked());
    assert_eq!(layer.opacity().get(), 1.0);
    assert_eq!(layer.objects(), []);
    assert_eq!(layer.shapes(), []);
    assert_eq!(layer.walls(), []);
    assert_eq!(floor().objects(), []);
    assert_eq!(walls().objects(), []);
}

#[test]
fn objects_layer_serializes_with_kind_objects_and_reads_back() {
    let json = serde_json::to_string(&objects()).unwrap();
    assert_eq!(
        json,
        r#"{"id":"00000000-0000-7000-8000-000000000003","name":"Objetos","visible":true,"locked":false,"opacity":1.0,"content":{"kind":"objects","objects":[]}}"#
    );
    assert_eq!(serde_json::from_str::<Layer>(&json).unwrap(), objects());
}

#[test]
fn first_objects_is_the_objetos_layer_with_the_third_id() {
    assert_eq!(Layer::first_objects(), objects());
}

#[test]
fn objects_mut_reaches_only_an_objects_layer() {
    assert!(floor().objects_mut().is_none());
    assert!(walls().objects_mut().is_none());
    assert!(objects().walls_mut().is_none());
    assert_eq!(objects().objects_mut(), Some(&mut Vec::new()));
}

#[test]
fn unknown_field_in_floor_content_is_refused() {
    let json = serde_json::to_string(&floor())
        .unwrap()
        .replace(r#""shapes":[]"#, r#""shapes":[],"texture":"pedra""#);
    let refused = serde_json::from_str::<Layer>(&json).unwrap_err();
    assert!(refused.to_string().contains("texture"), "{refused}");
}

#[test]
fn crate_setters_change_only_their_field() {
    let mut layer = floor();
    layer.set_name(LayerName::new("Água").unwrap());
    layer.set_visible(false);
    layer.set_locked(true);
    layer.set_opacity(Opacity::new(0.5).unwrap());
    layer.shapes_mut().push(dot(1));
    assert_eq!(layer.name().as_str(), "Água");
    assert!(!layer.visible() && layer.locked());
    assert_eq!(layer.opacity().get(), 0.5);
    assert_eq!(layer.shapes(), [dot(1)]);
    assert_eq!(layer.id(), LayerId::FIRST);
}

#[test]
fn first_lighting_is_the_empty_iluminacao_layer_with_the_fourth_id() {
    let layer = Layer::first_lighting();
    assert_eq!(layer.id(), LayerId::FOURTH);
    assert_eq!(layer.name().as_str(), "Iluminação");
    let empty = LayerContent::Lighting {
        lights: Vec::new(),
        areas: Vec::new(),
    };
    assert_eq!(layer.content(), &empty);
}

#[test]
fn lights_mut_and_areas_mut_reach_only_a_lighting_layer() {
    let mut lighting = Layer::first_lighting();
    assert!(lighting.lights_mut().is_some() && lighting.areas_mut().is_some());
    let mut floor = Layer::first_floor();
    assert!(floor.lights_mut().is_none() && floor.areas_mut().is_none());
}
