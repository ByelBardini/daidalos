//! Um cliente MCP monta um mapa inteiro pelo protocolo, sobre banco e stores
//! numa pasta temporária: o que o Claude faz numa conversa, sem o Claude.

#![allow(
    clippy::unwrap_used,
    reason = "teste de integração: os auxiliares fora do #[test] também falham pelo unwrap"
)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use daidalos_app::mcp::{AssetStores, McpPorts, serve};
use daidalos_app::services::{
    LocalAssetTagStore, LocalDatabase, LocalExportSink, LocalKitStore, LocalLibraryRepository,
    LocalObjectStore, LocalScatterSetStore, LocalTextureStore, SystemWallClock, UuidV7IdSource,
    library_path,
};
use rmcp::model::{CallToolRequestParams, CallToolResult};
use rmcp::service::RunningService;
use rmcp::{RoleClient, ServiceExt};
use serde_json::{Value, json};

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

const TOOLS: [&str; 26] = [
    "list_maps",
    "create_map",
    "update_map",
    "list_folders",
    "save_folder",
    "list_tags",
    "list_trash",
    "trash_item",
    "restore_item",
    "view_map",
    "export_map",
    "undo_edit",
    "get_map",
    "edit_layers",
    "edit_map_settings",
    "edit_notes",
    "list_catalog",
    "preview_catalog",
    "import_texture",
    "import_object",
    "import_kit",
    "set_object_tags",
    "save_scatter_set",
    "paint_floor",
    "erase_floor",
    "edit_walls",
];

const DRAWING_TOOLS: [&str; 5] = [
    "edit_openings",
    "place_objects",
    "edit_objects",
    "scatter_objects",
    "edit_lights",
];

struct TempFolder(PathBuf);

impl TempFolder {
    fn new() -> Self {
        let name = format!("daidalos-mcp-session-{}", uuid::Uuid::now_v7());
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        // O SQLite solta o arquivo numa thread própria, um instante depois.
        for _ in 0..50 {
            if std::fs::remove_dir_all(&self.0).is_ok() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}

fn stores_under(root: &Path) -> AssetStores {
    AssetStores {
        textures: Arc::new(LocalTextureStore::at(root.join("textures"))),
        objects: Arc::new(LocalObjectStore::at(root.join("objects"))),
        kits: Arc::new(LocalKitStore::at(root.join("kits"))),
        tags: Arc::new(LocalAssetTagStore::at(root.join("objects"))),
        scatter_sets: Arc::new(LocalScatterSetStore::at(root.join("objects"))),
    }
}

async fn ports_under(root: &Path) -> McpPorts {
    let database = LocalDatabase::open(&library_path(root)).await.unwrap();
    let ids = Arc::new(UuidV7IdSource);
    let clock = Arc::new(SystemWallClock);
    let library = LocalLibraryRepository::new(database, ids.clone(), clock.clone());
    McpPorts {
        library: Arc::new(library),
        ids,
        clock,
        stores: stores_under(&root.join(".daidalos")),
        export_sink: Arc::new(LocalExportSink),
        app_dir: root.join(".daidalos"),
        export_dir: Some(root.join("pictures")),
    }
}

struct Session {
    client: RunningService<RoleClient, ()>,
    // Por último: o cliente fecha antes de a pasta ser apagada.
    folder: TempFolder,
}

impl Session {
    async fn open() -> Self {
        let folder = TempFolder::new();
        let ports = ports_under(&folder.0).await;
        let (near, far) = tokio::io::duplex(1 << 20);
        tokio::spawn(serve(ports, far));
        let client = ().serve(near).await.unwrap();
        Self { client, folder }
    }

    async fn call(&self, tool: &'static str, arguments: Value) -> CallToolResult {
        let arguments = arguments.as_object().unwrap().clone();
        let request = CallToolRequestParams::new(tool).with_arguments(arguments);
        self.client.call_tool(request).await.unwrap()
    }

    /// A resposta em JSON de uma chamada que tem de dar certo.
    async fn ok(&self, tool: &'static str, arguments: Value) -> Value {
        let result = self.call(tool, arguments).await;
        assert_ne!(result.is_error, Some(true), "{tool}: {}", text_of(&result));
        serde_json::from_str(&text_of(&result)).unwrap()
    }
}

fn text_of(result: &CallToolResult) -> String {
    let texts = result.content.iter().filter_map(|block| block.as_text());
    texts.map(|block| block.text.as_str()).collect()
}

/// Largura e altura do cabeçalho de um PNG.
fn png_size(png: &[u8]) -> (u32, u32) {
    assert_eq!(png[..8], PNG_SIGNATURE, "not a PNG");
    let side = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
    (side(16), side(20))
}

async fn the_tools_are_listed(session: &Session) {
    let listed = session.client.list_all_tools().await.unwrap();
    let names: Vec<&str> = listed.iter().map(|tool| tool.name.as_ref()).collect();
    for tool in TOOLS.iter().chain(&DRAWING_TOOLS) {
        assert!(names.contains(tool), "{tool} missing from {names:?}");
    }
    assert_eq!(names.len(), TOOLS.len() + DRAWING_TOOLS.len());
}

/// O que algum cliente recusa ou perde, em qualquer profundidade do esquema.
const REFUSED_KEYWORDS: [&str; 6] = ["$ref", "$defs", "$schema", "oneOf", "const", "format"];

/// Os problemas de um esquema publicado; `properties` é um mapa de nomes, não
/// um esquema, então um campo chamado `format` não conta.
fn unportable_parts(schema: &Value, path: &str) -> Vec<String> {
    let Value::Object(node) = schema else {
        return Vec::new();
    };
    let mut found: Vec<String> = REFUSED_KEYWORDS
        .iter()
        .filter(|keyword| node.contains_key(**keyword))
        .map(|keyword| format!("{path}: {keyword}"))
        .collect();
    if node.get("type").is_some_and(|kind| !kind.is_string())
        || node.get("type") == Some(&json!("null"))
    {
        found.push(format!("{path}: type {}", node["type"]));
    }
    if node.get("type") == Some(&json!("array")) && !node.contains_key("items") {
        found.push(format!("{path}: array without items"));
    }
    for (key, child) in node {
        found.extend(unportable_children(key, child, &format!("{path}/{key}")));
    }
    found
}

fn unportable_children(key: &str, child: &Value, path: &str) -> Vec<String> {
    match (key, child) {
        ("properties", Value::Object(fields)) => fields
            .iter()
            .flat_map(|(name, field)| unportable_parts(field, &format!("{path}/{name}")))
            .collect(),
        ("anyOf" | "allOf", Value::Array(variants)) => variants
            .iter()
            .enumerate()
            .flat_map(|(at, variant)| unportable_parts(variant, &format!("{path}/{at}")))
            .collect(),
        ("items" | "additionalProperties", _) => unportable_parts(child, path),
        _ => Vec::new(),
    }
}

async fn every_schema_is_portable(session: &Session) {
    let listed = session.client.list_all_tools().await.unwrap();
    assert_eq!(listed.len(), TOOLS.len() + DRAWING_TOOLS.len());
    for tool in &listed {
        let schema = Value::Object((*tool.input_schema).clone());
        assert_eq!(schema["type"], "object", "{}: {schema}", tool.name);
        for composition in ["anyOf", "allOf", "oneOf", "not"] {
            assert!(
                schema.get(composition).is_none(),
                "{}: {composition} at the root",
                tool.name
            );
        }
        let found = unportable_parts(&schema, &tool.name);
        assert!(found.is_empty(), "{found:#?}");
    }
}

async fn a_room_is_built(session: &Session, map: &str) {
    let floor = json!({ "shape": "rect", "x": 0, "y": 0, "width": 10, "height": 8,
        "fill": { "color": "#6b5a45" } });
    let painted = json!({ "map_id": map, "items": [floor] });
    session.ok("paint_floor", painted).await;
    let room = json!({ "op": "add", "closed": true,
        "points": [[0, 0], [10, 0], [10, 8], [0, 8]] });
    let walls = json!({ "map_id": map, "operations": [room] });
    session.ok("edit_walls", walls).await;
    let door = json!({ "op": "add", "x": 4.5, "y": 0, "kind": "door" });
    let window = json!({ "op": "add", "x": 10, "y": 4.5, "kind": "window" });
    let openings = json!({ "map_id": map, "operations": [door, window] });
    session.ok("edit_openings", openings).await;
}

async fn the_room_is_furnished_and_lit(session: &Session, map: &str) {
    let catalog = session
        .ok(
            "list_catalog",
            json!({ "kind": "objects", "query": "barril" }),
        )
        .await;
    assert!(catalog.to_string().contains("barril"), "{catalog}");
    let barrel = json!({ "asset": "barril", "x": 2, "y": 2 });
    let objects = json!({ "map_id": map, "objects": [barrel] });
    session.ok("place_objects", objects).await;
    let torch = json!({ "op": "add_light", "x": 5, "y": 4, "radius": 6 });
    let lights = json!({ "map_id": map, "enabled": true, "operations": [torch] });
    session.ok("edit_lights", lights).await;
}

async fn the_layers_hold_what_was_drawn(session: &Session, map: &str) {
    let read = session.ok("get_map", json!({ "map_id": map })).await;
    let layers = read["layers"].as_array().unwrap();
    let counts = |kind: &str| {
        let found = layers.iter().find(|layer| layer["type"] == kind);
        found.unwrap()["counts"].to_string()
    };
    for (kind, expected) in [
        ("floor", r#""shapes":1"#),
        ("walls", r#""walls":1"#),
        ("objects", r#""objects":1"#),
        ("lighting", r#""lights":1"#),
    ] {
        assert!(counts(kind).contains(expected), "{kind}: {}", counts(kind));
    }
}

async fn the_map_is_seen(session: &Session, map: &str) {
    let seen = session.call("view_map", json!({ "map_id": map })).await;
    assert_ne!(seen.is_error, Some(true), "{}", text_of(&seen));
    let image = seen.content.iter().find_map(|block| block.as_image());
    let image = image.unwrap();
    assert_eq!(image.mime_type, "image/png");
    let (width, height) = png_size(&STANDARD.decode(&image.data).unwrap());
    let said: Value = serde_json::from_str(&text_of(&seen)).unwrap();
    assert_eq!(said["width"], json!(width));
    assert_eq!(said["height"], json!(height));
}

async fn the_map_is_exported(session: &Session, map: &str) {
    let asked = json!({ "map_id": map, "format": "png", "pixels_per_cell": 50 });
    let exported = session.ok("export_map", asked).await;
    let path = PathBuf::from(exported["path"].as_str().unwrap());
    assert!(path.starts_with(session.folder.0.join("pictures")));
    let (width, height) = png_size(&std::fs::read(&path).unwrap());
    assert_eq!(exported["width"], json!(width));
    assert_eq!(exported["height"], json!(height));
    assert!(width >= 500 && height >= 400, "{width} x {height}");
}

async fn an_unknown_parameter_is_refused(session: &Session, map: &str) {
    let asked = json!({ "map_id": map, "colour": "red" });
    let refused = session.call("get_map", asked).await;
    assert_eq!(refused.is_error, Some(true));
    let said = text_of(&refused);
    assert!(said.contains("unknown field `colour`"), "{said}");
}

#[tokio::test]
async fn an_mcp_client_builds_a_whole_map() {
    let session = Session::open().await;
    the_tools_are_listed(&session).await;
    every_schema_is_portable(&session).await;
    let created = session.ok("create_map", json!({ "name": "Cripta" })).await;
    let map = created["id"].as_str().unwrap();
    a_room_is_built(&session, map).await;
    the_room_is_furnished_and_lit(&session, map).await;
    the_layers_hold_what_was_drawn(&session, map).await;
    the_map_is_seen(&session, map).await;
    the_map_is_exported(&session, map).await;
    an_unknown_parameter_is_refused(&session, map).await;
}
