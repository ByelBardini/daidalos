use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use daidalos_api::library::MapId;
use daidalos_api::maps::SaveMapDocumentRequest;
use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    AreaFill, Color, ExportArea, LayerId, MapDocument, Note, NoteIcon, NoteId, NoteText, Paint,
    ShapeId,
};
use daidalos_core::geometry::{CellCoord, ShapeGeometry, WorldPoint, WorldRect};
use serde_json::{Value, json};

use super::*;
use crate::mcp::McpPorts;
use crate::mcp::test_support::{TestMcp, params};
use crate::services::{InMemoryExportSink, LocalExportSink};

async fn new_map(mcp: &TestMcp) -> String {
    let created = mcp
        .server
        .create_map(params(json!({ "name": "Cripta" })))
        .await
        .unwrap();
    let created: Value = serde_json::from_str(&created).unwrap();
    created["id"].as_str().unwrap().to_owned()
}

async fn change(mcp: &TestMcp, id: &str, edit: impl FnOnce(&mut MapDocument)) {
    let id = MapId::new(id);
    let mut map = mcp.ports.library.get_map(&id).await.unwrap();
    edit(&mut map.document);
    let request = SaveMapDocumentRequest::new(map.summary.doc_version, map.document);
    mcp.ports
        .library
        .save_map_document(&id, &request)
        .await
        .unwrap();
}

fn floor(map: &mut MapDocument, columns: f32, rows: f32) {
    let corner = |x, y| WorldPoint::new(x, y).unwrap();
    let rect = WorldRect::from_corners(corner(0.0, 0.0), corner(columns, rows));
    let shape = AreaFill::new(
        ShapeId::from_uuid(uuid::Uuid::from_u128(1)),
        ShapeGeometry::rect(rect).unwrap(),
        Some(Paint::Solid(Color::rgb(80, 60, 40))),
        None,
    );
    let layer = LayerId::FIRST;
    EditCommand::AddShape { layer, shape }.apply(map).unwrap();
}

/// Um mapa com uma sala de `columns` × `rows` células.
async fn room(mcp: &TestMcp, columns: f32, rows: f32) -> String {
    let id = new_map(mcp).await;
    change(mcp, &id, |map| floor(map, columns, rows)).await;
    id
}

/// O mesmo servidor gravando no disco da pasta temporária.
fn on_disk(mcp: &mut TestMcp) {
    let ports = McpPorts {
        export_sink: Arc::new(LocalExportSink),
        ..(*mcp.ports).clone()
    };
    swap(mcp, ports);
}

fn swap(mcp: &mut TestMcp, ports: McpPorts) {
    mcp.server = DaidalosServer::new(Arc::new(ports));
    mcp.ports = mcp.server.ports.clone();
}

async fn export(mcp: &TestMcp, ask: Value) -> Result<Value, String> {
    let done = mcp.server.export_map(params(ask)).await;
    match done {
        Ok(text) => Ok(serde_json::from_str(&text).unwrap()),
        Err(failure) => Err(failure.to_string()),
    }
}

fn path_of(reply: &Value) -> PathBuf {
    PathBuf::from(reply["path"].as_str().unwrap())
}

fn files(mcp: &TestMcp) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(mcp.ports.export_dir.as_ref().unwrap()) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[tokio::test]
async fn exporting_twice_creates_two_files_and_keeps_the_first() {
    let mut mcp = TestMcp::new().await;
    on_disk(&mut mcp);
    let id = room(&mcp, 4.0, 2.0).await;
    let ask = json!({ "map_id": id, "format": "png" });
    let first = export(&mcp, ask.clone()).await.unwrap();
    let bytes = std::fs::read(path_of(&first)).unwrap();
    let second = export(&mcp, ask).await.unwrap();
    assert_eq!(files(&mcp), ["Cripta (2).png", "Cripta.png"]);
    assert!(path_of(&second).ends_with("Cripta (2).png"));
    assert!(bytes.starts_with(b"\x89PNG"));
    assert_eq!(std::fs::read(path_of(&first)).unwrap(), bytes);
    assert_eq!(
        (&first["width"], &first["height"]),
        (&json!(420), &json!(280))
    );
    assert_eq!(first["missing_objects"], json!(0));
}

#[tokio::test]
async fn each_format_writes_its_own_file() {
    let mut mcp = TestMcp::new().await;
    on_disk(&mut mcp);
    let id = room(&mcp, 4.0, 2.0).await;
    let cases: [(&str, &str, &[u8]); 4] = [
        ("jpg", "jpg", b"\xFF\xD8"),
        ("webp", "webp", b"RIFF"),
        ("webp_lossless", "webp", b"RIFF"),
        ("lkmap", "lkmap", b"{"),
    ];
    for (format, extension, magic) in cases {
        let ask = json!({ "map_id": id, "format": format, "quality": 50 });
        let path = path_of(&export(&mcp, ask).await.unwrap());
        assert_eq!(path.extension().unwrap(), extension, "{format}");
        assert!(std::fs::read(path).unwrap().starts_with(magic), "{format}");
    }
}

#[tokio::test]
async fn the_marked_area_is_the_default_when_the_map_has_one() {
    let mcp = TestMcp::new().await;
    let id = room(&mcp, 4.0, 2.0).await;
    change(&mcp, &id, |map| {
        let area = ExportArea::new(CellCoord::new(0, 0), 3, 3).unwrap();
        let area = Some(area);
        EditCommand::SetExportArea { area }.apply(map).unwrap();
    })
    .await;
    let marked = export(&mcp, json!({ "map_id": id, "format": "png" })).await;
    assert_eq!(marked.unwrap()["width"], json!(210));
    let ask = json!({ "map_id": id, "format": "png", "area": "content", "pixels_per_cell": 50 });
    assert_eq!(export(&mcp, ask).await.unwrap()["width"], json!(300));
}

#[tokio::test]
async fn the_master_image_carries_the_legend_and_says_so_in_the_name() {
    let mcp = TestMcp::new().await;
    let id = room(&mcp, 4.0, 2.0).await;
    change(&mcp, &id, |map| {
        let note = Note {
            id: NoteId::from_uuid(uuid::Uuid::from_u128(9)),
            position: WorldPoint::new(1.0, 1.0).unwrap(),
            text: NoteText::new("armadilha").unwrap(),
            icon: NoteIcon::default(),
            color: Color::rgb(216, 178, 90),
        };
        let layer = LayerId::FIFTH;
        EditCommand::AddNotes {
            layer,
            notes: vec![note],
        }
        .apply(map)
        .unwrap();
    })
    .await;
    let ask = json!({ "map_id": id, "format": "png", "master": true });
    let reply = export(&mcp, ask).await.unwrap();
    assert!(path_of(&reply).ends_with("Cripta (mestre).png"), "{reply}");
    assert_eq!(reply["width"], json!(980));
}

#[tokio::test]
async fn an_empty_map_is_refused_with_the_reason() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    for format in ["png", "lkmap"] {
        let refused = export(&mcp, json!({ "map_id": id, "format": format })).await;
        let message = refused.unwrap_err();
        assert!(message.contains("nothing to export"), "{message}");
    }
    assert_eq!(files(&mcp), Vec::<String>::new());
}

#[tokio::test]
async fn limits_of_each_format_are_refused_before_any_file() {
    let mcp = TestMcp::new().await;
    let id = room(&mcp, 118.0, 4.0).await;
    let ask = json!({ "map_id": id, "format": "webp", "pixels_per_cell": 200 });
    let message = export(&mcp, ask).await.unwrap_err();
    assert!(message.contains("<= 16383 px"), "{message}");
    let lkmap = json!({ "map_id": id, "format": "lkmap" });
    let message = export(&mcp, lkmap).await.unwrap_err();
    assert!(message.contains("120 × 6"), "{message}");
    assert_eq!(files(&mcp), Vec::<String>::new());
}

#[tokio::test]
async fn bad_choices_are_refused_with_the_value() {
    let mcp = TestMcp::new().await;
    let id = room(&mcp, 4.0, 2.0).await;
    let notes = LayerId::FIFTH.to_string();
    let cases = [
        (json!({ "pixels_per_cell": 9 }), "9"),
        (json!({ "quality": 101 }), "101"),
        (json!({ "layers": ["nope"] }), "nope"),
        (json!({ "layers": [notes] }), "master"),
        (json!({ "area": "marked" }), "marked"),
        (json!({ "format": "lkmap", "master": true }), "master"),
    ];
    for (extra, cited) in cases {
        let mut ask = json!({ "map_id": id, "format": "png" });
        ask.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        let message = export(&mcp, ask).await.unwrap_err();
        assert!(message.contains(cited), "{cited}: {message}");
    }
}

#[tokio::test]
async fn only_the_chosen_layers_are_drawn() {
    let mcp = TestMcp::new().await;
    let id = room(&mcp, 4.0, 2.0).await;
    let walls = LayerId::SECOND.to_string();
    let ask = json!({ "map_id": id, "format": "png", "layers": [walls] });
    let message = export(&mcp, ask).await.unwrap_err();
    assert!(message.contains("nothing to export"), "{message}");
}

#[tokio::test]
async fn a_failing_sink_leaves_no_file_behind() {
    let mut mcp = TestMcp::new().await;
    let sink = Arc::new(InMemoryExportSink::failing_once(io::ErrorKind::StorageFull));
    let ports = McpPorts {
        export_sink: sink.clone(),
        ..(*mcp.ports).clone()
    };
    swap(&mut mcp, ports);
    let id = room(&mcp, 4.0, 2.0).await;
    let refused = export(&mcp, json!({ "map_id": id, "format": "png" })).await;
    let message = refused.unwrap_err();
    assert!(message.contains("Cripta.png"), "{message}");
    assert_eq!(sink.discarded(), 1);
    assert_eq!(files(&mcp), Vec::<String>::new());
}

#[tokio::test]
async fn without_a_pictures_folder_the_refusal_says_so() {
    let mut mcp = TestMcp::new().await;
    let ports = McpPorts {
        export_dir: None,
        ..(*mcp.ports).clone()
    };
    swap(&mut mcp, ports);
    let id = room(&mcp, 4.0, 2.0).await;
    let refused = export(&mcp, json!({ "map_id": id, "format": "png" })).await;
    let message = refused.unwrap_err();
    assert!(message.contains("pictures folder"), "{message}");
}
