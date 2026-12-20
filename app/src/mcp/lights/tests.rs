use daidalos_api::library::MapId;
use daidalos_core::document::{AreaEffect, Color, Layer, MapDocument};
use daidalos_core::geometry::{ShapeView, WorldPoint};
use serde_json::{Value, json};

use crate::mcp::failure::ToolFailure;
use crate::mcp::test_support::{TestMcp, params};

async fn new_map(mcp: &TestMcp) -> String {
    let ask = params(json!({ "name": "Cripta" }));
    let created = mcp.server.create_map(ask).await.unwrap();
    let created: Value = serde_json::from_str(&created).unwrap();
    created["id"].as_str().unwrap().to_owned()
}

async fn stored(mcp: &TestMcp, id: &str) -> MapDocument {
    let id = MapId::new(id);
    mcp.ports.library.get_map(&id).await.unwrap().document
}

async fn edit(mcp: &TestMcp, id: &str, mut ask: Value) -> Result<Value, ToolFailure> {
    ask["map_id"] = json!(id);
    let answer = mcp.server.edit_lights(params(ask)).await?;
    Ok(serde_json::from_str(&answer).unwrap())
}

fn lighting(document: &MapDocument) -> &Layer {
    let mut layers = document.layers().iter();
    let used = layers.find(|layer| !layer.lights().is_empty() || !layer.areas().is_empty());
    used.unwrap()
}

fn rect(x: f32, width: f32) -> Value {
    json!({ "kind": "rect", "x": x, "y": x, "width": width, "height": width })
}

#[tokio::test]
async fn turning_the_lighting_on_and_setting_the_ambient_is_saved() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let ask = json!({ "enabled": true, "ambient": { "color": "#102030", "darkness": 0.4 } });
    edit(&mcp, &id, ask).await.unwrap();
    let settings = stored(&mcp, &id).await.lighting();
    assert!(settings.enabled);
    assert_eq!(settings.ambient.color, Color::from_hex("#102030").unwrap());
    assert!((settings.ambient.darkness.get() - 0.4).abs() < 1e-6);
}

#[tokio::test]
async fn lights_are_added_changed_moved_and_removed() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let ask = json!({ "operations": [
        { "op": "add_light", "x": 2.0, "y": 3.0 },
        { "op": "add_light", "x": 8.0, "y": 8.0, "radius": 6.0, "color": "#0000ff" },
    ] });
    let made = edit(&mcp, &id, ask).await.unwrap();
    let (first, second) = (made["created"][0].clone(), made["created"][1].clone());
    let ask = json!({ "operations": [
        { "op": "change_light", "light_id": first, "intensity": 0.5, "softness": 1.0 },
        { "op": "move_light", "light_id": first, "x": 4.0, "y": 5.0 },
        { "op": "remove_light", "light_id": second },
    ] });
    edit(&mcp, &id, ask).await.unwrap();
    let document = stored(&mcp, &id).await;
    let lights = lighting(&document).lights();
    assert_eq!(lights.len(), 1);
    let light = lights[0];
    assert_eq!((light.position.x(), light.position.y()), (4.0, 5.0));
    assert!((light.source.intensity.get() - 0.5).abs() < 1e-6);
    assert!((light.source.softness.get() - 1.0).abs() < 1e-6);
    assert!((light.source.radius.get() - 4.0).abs() < 1e-6);
}

#[tokio::test]
async fn a_radius_out_of_range_is_refused_and_nothing_is_saved() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let before = stored(&mcp, &id).await;
    let ask = json!({ "enabled": true, "operations": [
        { "op": "add_light", "x": 1.0, "y": 1.0, "radius": 41.0 },
    ] });
    let refused = edit(&mcp, &id, ask).await.unwrap_err().to_string();
    assert!(refused.starts_with("operation 0: "), "{refused}");
    assert!(
        refused.contains("0.5..=40.0") && refused.contains("41"),
        "{refused}"
    );
    assert_eq!(stored(&mcp, &id).await, before);
}

#[tokio::test]
async fn areas_of_each_shape_and_effect_go_to_the_lighting_layer() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let ask = json!({ "operations": [
        { "op": "add_area", "effect": "magic_darkness", "shape": rect(1.0, 3.0) },
        { "op": "add_area", "effect": "light", "radius": 2.0,
          "shape": { "kind": "ellipse", "x": 8.0, "y": 8.0, "rx": 2.0, "ry": 1.0 } },
        { "op": "add_area", "effect": "ambient", "darkness": 0.8,
          "shape": { "kind": "polygon", "points": [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0]] } },
    ] });
    edit(&mcp, &id, ask).await.unwrap();
    let document = stored(&mcp, &id).await;
    let areas = lighting(&document).areas();
    assert_eq!(areas[0].effect, AreaEffect::MagicDarkness);
    assert!(
        matches!(areas[1].effect, AreaEffect::Light(glow) if (glow.radius.get() - 2.0).abs() < 1e-6)
    );
    assert!(
        matches!(areas[2].effect, AreaEffect::Ambient(air) if (air.darkness.get() - 0.8).abs() < 1e-6)
    );
    assert!(matches!(
        areas[2].geometry.view(),
        ShapeView::Polygon { .. }
    ));
}

#[tokio::test]
async fn an_area_changes_moves_and_is_removed() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let add = json!({ "op": "add_area", "effect": "ambient", "shape": rect(0.0, 2.0) });
    let made = edit(&mcp, &id, json!({ "operations": [add] }))
        .await
        .unwrap();
    let area = made["created"][0].clone();
    let ask = json!({ "operations": [
        { "op": "change_area", "area_id": area, "effect": "light", "intensity": 0.3 },
        { "op": "move_area", "area_id": area, "dx": 1.0, "dy": 2.0 },
    ] });
    edit(&mcp, &id, ask).await.unwrap();
    let document = stored(&mcp, &id).await;
    let changed = &lighting(&document).areas()[0];
    assert!(
        matches!(changed.effect, AreaEffect::Light(glow) if (glow.intensity.get() - 0.3).abs() < 1e-6)
    );
    assert!(
        changed
            .geometry
            .contains(WorldPoint::new(2.5, 3.5).unwrap())
    );
    let ask = json!({ "operations": [{ "op": "remove_area", "area_id": area }] });
    edit(&mcp, &id, ask).await.unwrap();
    let document = stored(&mcp, &id).await;
    assert!(
        document
            .layers()
            .iter()
            .all(|layer| layer.areas().is_empty())
    );
}

#[tokio::test]
async fn a_value_the_effect_does_not_have_and_an_empty_call_are_refused() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let add = json!({ "op": "add_area", "effect": "magic_darkness", "color": "#ffffff",
                      "shape": rect(0.0, 2.0) });
    let refused = edit(&mcp, &id, json!({ "operations": [add] })).await;
    let refused = refused.unwrap_err().to_string();
    assert!(
        refused.contains("color") && refused.contains("magic_darkness"),
        "{refused}"
    );
    let refused = edit(&mcp, &id, json!({})).await.unwrap_err().to_string();
    assert!(refused.contains("nothing to change"), "{refused}");
}
