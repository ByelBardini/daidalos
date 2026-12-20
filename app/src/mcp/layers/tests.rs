use daidalos_api::library::MapId;
use daidalos_core::document::{ExportArea, GridLineStyle, MapDocument, NoteIcon};
use serde_json::{Value, json};

use super::{EditLayers, EditNotes};
use crate::mcp::failure::ToolFailure;
use crate::mcp::test_support::{TestMcp, params};

const FLOOR: &str = "00000000-0000-7000-8000-000000000001";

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

async fn layers(mcp: &TestMcp, id: &str, operations: Value) -> Result<Value, ToolFailure> {
    let ask = params(json!({ "map_id": id, "operations": operations }));
    let answer = mcp.server.edit_layers(ask).await?;
    Ok(serde_json::from_str(&answer).unwrap())
}

async fn notes(mcp: &TestMcp, id: &str, operations: Value) -> Result<Value, ToolFailure> {
    let ask = params(json!({ "map_id": id, "operations": operations }));
    let answer = mcp.server.edit_notes(ask).await?;
    Ok(serde_json::from_str(&answer).unwrap())
}

async fn settings(mcp: &TestMcp, ask: Value) -> Result<String, ToolFailure> {
    mcp.server.edit_map_settings(params(ask)).await
}

#[tokio::test]
async fn every_layer_operation_is_applied_in_order() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let added = layers(
        &mcp,
        &id,
        json!([{ "op": "add", "type": "floor", "name": "Água" }]),
    )
    .await
    .unwrap();
    let water = added["created"][0].clone();
    let operations = json!([
        { "op": "move", "layer_id": water, "to_index": 0 },
        { "op": "rename", "layer_id": water, "name": "Lago" },
        { "op": "set_visible", "layer_id": water, "visible": false },
        { "op": "set_opacity", "layer_id": water, "opacity": 0.5 },
        { "op": "set_locked", "layer_id": water, "locked": true },
        { "op": "remove", "layer_id": FLOOR },
    ]);
    layers(&mcp, &id, operations).await.unwrap();
    let document = stored(&mcp, &id).await;
    let bottom = &document.layers()[0];
    assert_eq!(bottom.name().as_str(), "Lago");
    assert!(!bottom.visible() && bottom.locked());
    assert!((bottom.opacity().get() - 0.5).abs() < f32::EPSILON);
    assert_eq!(document.layers().len(), 5);
}

#[tokio::test]
async fn removing_a_locked_layer_is_refused_and_nothing_is_saved() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let before = stored(&mcp, &id).await;
    let operations = json!([
        { "op": "set_locked", "layer_id": FLOOR, "locked": true },
        { "op": "remove", "layer_id": FLOOR },
    ]);
    let refused = layers(&mcp, &id, operations).await.unwrap_err().to_string();
    assert!(
        refused.starts_with(r#"operation 1: layer "Chão""#),
        "{refused}"
    );
    assert!(refused.contains("set_locked"), "{refused}");
    assert_eq!(stored(&mcp, &id).await, before);
}

#[tokio::test]
async fn an_opacity_above_1_is_refused() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let operations = json!([{ "op": "set_opacity", "layer_id": FLOOR, "opacity": 2.0 }]);
    let refused = layers(&mcp, &id, operations).await.unwrap_err().to_string();
    assert!(refused.contains("0.0..=1.0, got 2"), "{refused}");
}

#[test]
fn an_unknown_field_in_an_operation_is_refused() {
    let layer = json!({ "map_id": "m", "operations": [
        { "op": "remove", "layer_id": FLOOR, "force": true },
    ] });
    assert!(serde_json::from_value::<EditLayers>(layer).is_err());
    let note = json!({ "map_id": "m", "operations": [
        { "op": "remove", "note_id": "n", "force": true },
    ] });
    assert!(serde_json::from_value::<EditNotes>(note).is_err());
}

#[tokio::test]
async fn grid_changes_only_the_fields_given_and_the_area_is_marked_and_cleared() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let before = stored(&mcp, &id).await.grid();
    let ask = json!({
        "map_id": id,
        "grid": { "color": "#c8102e", "style": "dotted" },
        "export_area": { "x": -1, "y": 2, "columns": 24, "rows": 18 },
    });
    settings(&mcp, ask).await.unwrap();
    let document = stored(&mcp, &id).await;
    assert_eq!(document.grid().color.to_hex(), "#c8102e");
    assert_eq!(document.grid().style, GridLineStyle::Dotted);
    assert_eq!(document.grid().opacity, before.opacity);
    assert_eq!(document.export_area().map(ExportArea::columns), Some(24));
    let clear = json!({ "map_id": id, "clear_export_area": true });
    settings(&mcp, clear).await.unwrap();
    assert_eq!(stored(&mcp, &id).await.export_area(), None);
}

#[tokio::test]
async fn bad_settings_are_refused_citing_the_value() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let area = json!({ "x": 0, "y": 0, "columns": 0, "rows": 1 });
    let cases = [
        (json!({ "map_id": id }), "nothing to change"),
        (json!({ "map_id": id, "grid": { "color": "red" } }), "red"),
        (json!({ "map_id": id, "grid": { "thickness": 0.9 } }), "0.9"),
        (json!({ "map_id": id, "export_area": area }), "0 × 1"),
        (
            json!({ "map_id": id, "export_area": area, "clear_export_area": true }),
            "not both",
        ),
    ];
    for (ask, expected) in cases {
        let refused = settings(&mcp, ask).await.unwrap_err().to_string();
        assert!(refused.contains(expected), "{refused}");
    }
}

#[tokio::test]
async fn a_note_is_added_changed_moved_and_removed() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let operations = json!([
        { "op": "add", "x": 1.0, "y": 1.0 },
        { "op": "add", "x": 2.0, "y": 2.0, "text": "Baú", "icon": "treasure" },
    ]);
    let added = notes(&mcp, &id, operations).await.unwrap();
    let (first, second) = (added["created"][0].clone(), added["created"][1].clone());
    let operations = json!([
        { "op": "change", "note_id": first, "icon": "danger", "color": "#d9573b" },
        { "op": "move", "note_id": second, "x": 7.5, "index": 0 },
    ]);
    notes(&mcp, &id, operations).await.unwrap();
    let document = stored(&mcp, &id).await;
    let kept = document.layers()[4].notes();
    assert_eq!(kept[0].text.as_str(), "Baú");
    assert_eq!(kept[0].icon, NoteIcon::Treasure);
    assert!((kept[0].position.x() - 7.5).abs() < f32::EPSILON);
    assert!((kept[0].position.y() - 2.0).abs() < f32::EPSILON);
    assert_eq!(kept[1].icon, NoteIcon::Danger);
    assert_eq!(kept[1].color.to_hex(), "#d9573b");
    let operations = json!([{ "op": "remove", "note_id": first }]);
    notes(&mcp, &id, operations).await.unwrap();
    assert_eq!(stored(&mcp, &id).await.layers()[4].notes().len(), 1);
}

#[tokio::test]
async fn a_note_of_2001_characters_is_refused_and_nothing_is_saved() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let before = stored(&mcp, &id).await;
    let operations = json!([
        { "op": "add", "x": 1.0, "y": 1.0 },
        { "op": "add", "x": 1.0, "y": 1.0, "text": "a".repeat(2001) },
    ]);
    let refused = notes(&mcp, &id, operations).await.unwrap_err().to_string();
    assert!(refused.starts_with("operation 1:"), "{refused}");
    assert!(refused.contains("got 2001"), "{refused}");
    assert_eq!(stored(&mcp, &id).await, before);
}

#[tokio::test]
async fn a_note_on_a_locked_layer_names_it() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let notes_layer = "00000000-0000-7000-8000-000000000005";
    let lock = json!([{ "op": "set_locked", "layer_id": notes_layer, "locked": true }]);
    layers(&mcp, &id, lock).await.unwrap();
    let add = json!([{ "op": "add", "x": 1.0, "y": 1.0 }]);
    let refused = notes(&mcp, &id, add).await.unwrap_err().to_string();
    assert!(refused.contains(r#"layer "Notas""#), "{refused}");
    assert!(refused.contains("set_locked"), "{refused}");
}
