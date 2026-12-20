use serde_json::{Value, json};

use crate::mcp::test_support::{TestMcp, params};

async fn new_map(mcp: &TestMcp) -> String {
    let ask = params(json!({ "name": "Cripta" }));
    let created = mcp.server.create_map(ask).await.unwrap();
    let created: Value = serde_json::from_str(&created).unwrap();
    created["id"].as_str().unwrap().to_owned()
}

async fn read(mcp: &TestMcp, ask: Value) -> Value {
    let answer = mcp.server.get_map(params(ask)).await.unwrap();
    serde_json::from_str(&answer).unwrap()
}

#[tokio::test]
async fn the_summary_lists_the_layers_bottom_first_with_counts() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let map = read(&mcp, json!({ "map_id": id })).await;
    let types: Vec<&str> = map["layers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|layer| layer["type"].as_str().unwrap())
        .collect();
    assert_eq!(types, ["floor", "walls", "objects", "lighting", "notes"]);
    assert_eq!(
        map["layers"][1]["counts"],
        json!({ "walls": 0, "openings": 0 })
    );
    assert_eq!(map["content_bounds"], Value::Null);
    assert_eq!(map["grid"]["visible"], true);
    assert_eq!(map["name"], "Cripta");
}

#[tokio::test]
async fn a_layer_is_read_200_items_at_a_time() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let operations: Vec<Value> = (0..201)
        .map(|column| json!({ "op": "add", "x": column, "y": 0 }))
        .collect();
    let ask = params(json!({ "map_id": id, "operations": operations }));
    mcp.server.edit_notes(ask).await.unwrap();
    let map = read(&mcp, json!({ "map_id": id })).await;
    let notes = map["layers"][4]["layer_id"].clone();
    let first = read(&mcp, json!({ "map_id": id, "layer_id": notes })).await;
    assert_eq!(first["total"], 201);
    assert_eq!(first["items"].as_array().unwrap().len(), 200);
    assert_eq!(first["items"][0]["number"], 1);
    assert_eq!(first["next_offset"], 200);
    let ask = json!({ "map_id": id, "layer_id": notes, "offset": 200 });
    let rest = read(&mcp, ask).await;
    assert_eq!(rest["items"].as_array().unwrap().len(), 1);
    assert_eq!(rest["items"][0]["position"], json!([200.0, 0.0]));
    assert_eq!(rest["next_offset"], Value::Null);
}

#[tokio::test]
async fn a_layer_of_another_map_is_refused_citing_the_id() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let other = "00000000-0000-0000-0000-000000000999";
    let ask = params(json!({ "map_id": id, "layer_id": other }));
    let refused = mcp.server.get_map(ask).await.unwrap_err().to_string();
    assert!(refused.contains(other), "{refused}");
}
