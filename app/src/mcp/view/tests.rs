use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use super::*;
use crate::mcp::McpPorts;
use crate::mcp::test_support::{TestMcp, params};
use crate::services::LocalExportSink;

async fn new_map(mcp: &TestMcp) -> String {
    let created = mcp
        .server
        .create_map(params(json!({ "name": "Cripta" })))
        .await
        .unwrap();
    let created: Value = serde_json::from_str(&created).unwrap();
    created["id"].as_str().unwrap().to_owned()
}

async fn view(mcp: &TestMcp, ask: Value) -> Result<CallToolResult, ToolFailure> {
    mcp.server.view_map(params(ask)).await
}

fn picture(result: &CallToolResult) -> Vec<u8> {
    let image = result.content.iter().find_map(|block| block.as_image());
    let image = image.expect("an image block");
    assert_eq!(image.mime_type, "image/png");
    STANDARD.decode(&image.data).unwrap()
}

fn reply(result: &CallToolResult) -> Value {
    let text = result.content.iter().find_map(|block| block.as_text());
    serde_json::from_str(&text.expect("a text block").text).unwrap()
}

#[tokio::test]
async fn an_empty_map_is_seen_as_a_png_that_is_also_saved() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let seen = view(&mcp, json!({ "map_id": id })).await.unwrap();
    let png = picture(&seen);
    assert!(png.starts_with(b"\x89PNG"));
    let said = reply(&seen);
    let path = mcp.ports.app_dir.join("previews").join(format!("{id}.png"));
    assert_eq!(said["path"], path.display().to_string());
    assert_eq!(mcp.sink.committed(&path), Some(png));
    assert_eq!(
        said["region"],
        json!({ "x": 0, "y": 0, "columns": 20, "rows": 15 })
    );
}

#[tokio::test]
async fn the_region_and_size_asked_are_what_is_drawn() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let ask = json!({
        "map_id": id, "rulers": false, "max_side": 400,
        "region": { "x": -2, "y": 3, "columns": 10, "rows": 5 },
    });
    let said = reply(&view(&mcp, ask).await.unwrap());
    assert_eq!(
        said["region"],
        json!({ "x": -2, "y": 3, "columns": 10, "rows": 5 })
    );
    assert_eq!(
        (&said["width"], &said["height"]),
        (&json!(400), &json!(200))
    );
    assert_eq!(said["pixels_per_cell"], json!(40.0));
}

#[tokio::test]
async fn rulers_add_a_band_outside_the_drawing() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let said = reply(
        &view(&mcp, json!({ "map_id": id, "max_side": 400 }))
            .await
            .unwrap(),
    );
    assert_eq!(
        (&said["width"], &said["height"]),
        (&json!(432), &json!(332))
    );
    assert_eq!(said["pixels_per_cell"], json!(20.0));
}

#[tokio::test]
async fn a_max_side_out_of_range_is_refused_with_the_value() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    for side in [399, 2401, 5000] {
        let refused = view(&mcp, json!({ "map_id": id, "max_side": side })).await;
        let message = refused.unwrap_err().to_string();
        assert!(message.contains(&side.to_string()), "{message}");
        assert!(message.contains("400..=2400"), "{message}");
    }
}

#[tokio::test]
async fn an_empty_region_and_a_missing_map_are_refused() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let region = json!({ "x": 0, "y": 0, "columns": 0, "rows": 5 });
    let refused = view(&mcp, json!({ "map_id": id, "region": region })).await;
    let message = refused.unwrap_err().to_string();
    assert!(message.contains("1..=1000"), "{message}");
    let missing = view(&mcp, json!({ "map_id": "m-9" })).await;
    let message = missing.unwrap_err().to_string();
    assert!(
        message.starts_with(r#"map_id "m-9": not found"#),
        "{message}"
    );
}

#[tokio::test]
async fn the_preview_lands_on_disk_and_is_replaced_by_the_next_view() {
    let mut mcp = TestMcp::new().await;
    let ports = McpPorts {
        export_sink: std::sync::Arc::new(LocalExportSink),
        ..(*mcp.ports).clone()
    };
    mcp.server = DaidalosServer::new(std::sync::Arc::new(ports));
    let id = new_map(&mcp).await;
    view(&mcp, json!({ "map_id": id })).await.unwrap();
    let seen = view(&mcp, json!({ "map_id": id, "max_side": 500 })).await;
    let seen = seen.unwrap();
    let path = reply(&seen)["path"].as_str().unwrap().to_owned();
    assert_eq!(std::fs::read(path).unwrap(), picture(&seen));
}
