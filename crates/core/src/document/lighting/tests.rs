use uuid::Uuid;

use super::*;
use crate::geometry::WorldRect;

const SOURCE_JSON: &str = r##"{"color":"#ffd9a0","intensity":0.9,"radius":4.0,"softness":0.5}"##;
const SETTINGS_JSON: &str = r##"{"enabled":false,"ambient":{"color":"#1b2440","darkness":0.7}}"##;

type Read = fn(f32) -> Result<f32, LightingError>;

/// (nome, construtor, mínimo, máximo, abaixo, acima, faixa na mensagem)
const RANGES: [(&str, Read, f32, f32, f32, f32, &str); 4] = [
    (
        "radius",
        |raw| LightRadius::new(raw).map(LightRadius::get),
        0.5,
        40.0,
        0.49,
        40.5,
        "0.5..=40.0",
    ),
    (
        "intensity",
        |raw| LightIntensity::new(raw).map(LightIntensity::get),
        0.05,
        1.0,
        0.04,
        1.01,
        "0.05..=1.0",
    ),
    (
        "softness",
        |raw| LightSoftness::new(raw).map(LightSoftness::get),
        0.0,
        1.0,
        -0.01,
        1.01,
        "0.0..=1.0",
    ),
    (
        "darkness",
        |raw| Darkness::new(raw).map(Darkness::get),
        0.0,
        1.0,
        -0.01,
        1.01,
        "0.0..=1.0",
    ),
];

fn point_light() -> PointLight {
    PointLight {
        id: LightId::from_uuid(Uuid::from_u128(1)),
        position: WorldPoint::new(2.0, 3.0).unwrap(),
        source: LightSource::DEFAULT,
    }
}

fn area(effect: AreaEffect) -> LightArea {
    let min = WorldPoint::new(0.0, 0.0).unwrap();
    let max = WorldPoint::new(4.0, 3.0).unwrap();
    LightArea {
        id: AreaId::from_uuid(Uuid::from_u128(2)),
        geometry: ShapeGeometry::rect(WorldRect::from_corners(min, max)).unwrap(),
        effect,
    }
}

fn dusk() -> AreaEffect {
    AreaEffect::Ambient(Ambient {
        color: Color::rgb(0x6b, 0x3f, 0x2a),
        darkness: Darkness::new(0.45).unwrap(),
    })
}

#[test]
fn light_values_accept_both_limits() {
    for (name, read, min, max, ..) in RANGES {
        assert_eq!(read(min), Ok(min), "{name}");
        assert_eq!(read(max), Ok(max), "{name}");
    }
}

#[test]
fn light_values_refuse_outside_and_nan_citing_value_and_range() {
    for (name, read, _, _, below, above, range) in RANGES {
        for value in [below, above, f32::NAN] {
            let message = read(value).unwrap_err().to_string();
            assert!(message.contains(name), "{message}");
            assert!(message.contains(&value.to_string()), "{message}");
            assert!(message.contains(range), "{message}");
        }
    }
}

#[test]
fn default_settings_are_off_with_the_night_ambient() {
    let json = serde_json::to_string(&LightingSettings::default()).unwrap();
    assert_eq!(json, SETTINGS_JSON);
    let back: LightingSettings = serde_json::from_str(&json).unwrap();
    assert_eq!(back, LightingSettings::default());
}

#[test]
fn default_light_source_is_the_tool_light() {
    let json = serde_json::to_string(&LightSource::DEFAULT).unwrap();
    assert_eq!(json, SOURCE_JSON);
}

#[test]
fn point_light_round_trips_through_json() {
    let json = serde_json::to_string(&point_light()).unwrap();
    let back: PointLight = serde_json::from_str(&json).unwrap();
    assert_eq!(back, point_light());
}

#[test]
fn light_area_round_trips_with_both_effects() {
    for effect in [
        dusk(),
        AreaEffect::MagicDarkness,
        AreaEffect::Light(LightSource::DEFAULT),
    ] {
        let json = serde_json::to_string(&area(effect)).unwrap();
        let back: LightArea = serde_json::from_str(&json).unwrap();
        assert_eq!(back, area(effect), "{json}");
    }
}

#[test]
fn area_effects_are_tagged_by_kind() {
    let ambient = serde_json::to_string(&dusk()).unwrap();
    assert_eq!(
        ambient,
        r##"{"kind":"ambient","color":"#6b3f2a","darkness":0.45}"##
    );
    let magic = serde_json::to_string(&AreaEffect::MagicDarkness).unwrap();
    assert_eq!(magic, r#"{"kind":"magic_darkness"}"#);
}

fn assert_refuses_extra<T: serde::de::DeserializeOwned + Serialize>(value: &T) {
    let mut json = serde_json::to_value(value).unwrap();
    json["flicker"] = true.into();
    let message = serde_json::from_value::<T>(json).err().unwrap().to_string();
    assert!(message.contains("flicker"), "{message}");
}

#[test]
fn every_lighting_struct_refuses_an_unknown_field() {
    assert_refuses_extra(&LightSource::DEFAULT);
    assert_refuses_extra(&Ambient::default());
    assert_refuses_extra(&LightingSettings::default());
    assert_refuses_extra(&point_light());
    assert_refuses_extra(&area(AreaEffect::MagicDarkness));
    assert_refuses_extra(&dusk());
    assert_refuses_extra(&AreaEffect::MagicDarkness);
    assert_refuses_extra(&AreaEffect::Light(LightSource::DEFAULT));
    assert_refuses_extra(&LightSource::DEFAULT);
}

#[test]
fn out_of_range_radius_in_json_is_refused_citing_the_value() {
    let json = SOURCE_JSON.replace("4.0", "41.0");
    let refused = serde_json::from_str::<LightSource>(&json).unwrap_err();
    assert!(refused.to_string().contains("41"), "{refused}");
}

#[test]
fn a_light_area_saved_without_reach_gets_the_default_radius() {
    let saved = r##"{"kind":"light","color":"#ffd9a0","intensity":0.9,"softness":0.5}"##;
    let effect: AreaEffect = serde_json::from_str(saved).unwrap();
    assert_eq!(effect, AreaEffect::Light(LightSource::DEFAULT));
}
