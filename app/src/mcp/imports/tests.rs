use daidalos_core::document::{ContentHash, DocumentName, MapDocument};
use daidalos_core::export::{InspectionRequest, render_inspection};
use daidalos_core::texture::check_texture_image;
use serde_json::{Value, json};

use crate::mcp::failure::ToolFailure;
use crate::mcp::test_support::{TestMcp, params};
use crate::services::{ObjectPack, PackRenderAssets, TexturePack};

fn parsed(reply: Result<String, ToolFailure>) -> Value {
    serde_json::from_str(&reply.unwrap()).unwrap()
}

fn refusal(reply: Result<String, ToolFailure>) -> String {
    reply.unwrap_err().to_string()
}

/// Grava `bytes` na pasta do teste e devolve o caminho absoluto.
fn file(mcp: &TestMcp, name: &str, bytes: &[u8]) -> String {
    let path = mcp.folder.path().join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, bytes).unwrap();
    path.to_str().unwrap().to_owned()
}

fn barrel() -> &'static [u8] {
    ObjectPack::find("barril").unwrap().bytes
}

async fn objects(mcp: &TestMcp) -> Vec<Value> {
    let ask = params(json!({"kind": "objects"}));
    let listed = parsed(mcp.server.list_catalog(ask).await);
    let all = listed["objects"].as_array().unwrap().clone();
    all.into_iter()
        .filter(|object| object["source"] != "pack")
        .collect()
}

#[tokio::test]
async fn an_imported_texture_gives_the_hash_the_floor_can_paint_with() {
    let mcp = TestMcp::new().await;
    let path = file(
        &mcp,
        "musgo.png",
        TexturePack::find("cascalho").unwrap().bytes,
    );
    let imported = parsed(
        mcp.server
            .import_texture(params(json!({"path": path})))
            .await,
    );
    let hash = ContentHash::from_hex(imported["hash"].as_str().unwrap()).unwrap();
    assert!(mcp.ports.stores.textures.load(&hash).unwrap().is_some());
    assert_eq!(imported["reduced"], false);
}

#[tokio::test]
async fn a_missing_relative_or_foreign_path_is_refused_citing_it() {
    let mcp = TestMcp::new().await;
    let missing = mcp.folder.path().join("sumiu.png");
    let text = file(&mcp, "nota.png", b"not an image");
    for path in [missing.to_str().unwrap(), "relativo.png", text.as_str()] {
        let ask = params(json!({"path": path}));
        let message = refusal(mcp.server.import_texture(ask).await);
        assert!(message.contains(&format!("{path:?}")), "{message}");
    }
}

#[tokio::test]
async fn an_imported_object_shows_up_in_the_catalog() {
    let mcp = TestMcp::new().await;
    let path = file(&mcp, "barril.png", barrel());
    let ask = json!({"path": path, "name": "Meu barril", "width_cells": 2.0});
    let imported = parsed(mcp.server.import_object(params(ask)).await);
    let listed = objects(&mcp).await;
    assert_eq!(listed[0]["name"], "Meu barril");
    assert_eq!(listed[0]["hash"], imported["hash"]);
    assert_eq!(listed[0]["size"], json!([2.0, 2.0]));
    assert_eq!(listed[0]["source"], "imported");
}

#[tokio::test]
async fn an_object_width_out_of_range_is_refused_citing_path_and_value() {
    let mcp = TestMcp::new().await;
    let path = file(&mcp, "barril.png", barrel());
    let ask = json!({"path": path, "name": "Barril", "width_cells": 21.0});
    let message = refusal(mcp.server.import_object(params(ask)).await);
    assert!(message.contains("got 21"), "{message}");
    assert!(message.contains("barril.png"), "{message}");
    assert_eq!(objects(&mcp).await, Vec::<Value>::new());
}

#[tokio::test]
async fn an_imported_kit_lists_its_objects_and_reports_what_it_skipped() {
    let mcp = TestMcp::new().await;
    file(&mcp, "Gelo/trono.png", barrel());
    file(&mcp, "Gelo/quebrado.png", b"not an image");
    let folder = mcp.folder.path().join("Gelo");
    let ask = json!({"folder": folder.to_str().unwrap()});
    let summary = parsed(mcp.server.import_kit(params(ask)).await);
    assert_eq!(summary["name"], "Gelo");
    assert_eq!(summary["objects"], 1);
    assert_eq!(summary["skipped"][0]["path"], "quebrado.png");
    assert_eq!(objects(&mcp).await[0]["kit"], "Gelo");
}

#[tokio::test]
async fn a_folder_without_images_or_missing_is_refused() {
    let mcp = TestMcp::new().await;
    file(&mcp, "Vazia/leia.txt", b"nothing");
    for name in ["Vazia", "Sumida"] {
        let folder = mcp.folder.path().join(name);
        let ask = json!({"folder": folder.to_str().unwrap()});
        let message = refusal(mcp.server.import_kit(params(ask)).await);
        assert!(message.contains(name), "{message}");
    }
    assert_eq!(mcp.ports.stores.kits.list(), Ok(Vec::new()));
}

#[tokio::test]
async fn object_tags_are_saved_and_filter_the_catalog() {
    let mcp = TestMcp::new().await;
    let ask = json!({"object": "barril", "tags": ["madeira", "Madeira"]});
    let saved = parsed(mcp.server.set_object_tags(params(ask)).await);
    assert_eq!(saved["tags"], json!(["madeira"]));
    let ask = params(json!({"kind": "objects", "tag": "MADEIRA"}));
    let found = parsed(mcp.server.list_catalog(ask).await);
    assert_eq!(found["objects"].as_array().unwrap().len(), 1);
    assert_eq!(found["objects"][0]["id"], "barril");
}

#[tokio::test]
async fn tags_on_an_unknown_object_or_blank_tags_are_refused() {
    let mcp = TestMcp::new().await;
    for (object, tag, cited) in [("dragao", "x", "dragao"), ("barril", "  ", "\"  \"")] {
        let ask = params(json!({"object": object, "tags": [tag]}));
        let message = refusal(mcp.server.set_object_tags(ask).await);
        assert!(message.contains(cited), "{message}");
    }
}

#[tokio::test]
async fn a_saved_scatter_set_keeps_the_catalog_size_and_clamps_the_brush() {
    let mcp = TestMcp::new().await;
    let ask = json!({"name": "Adega", "objects": ["barril"], "brush": {"radius": 99.0}});
    mcp.server.save_scatter_set(params(ask)).await.unwrap();
    let sets = mcp.ports.stores.scatter_sets.list().unwrap();
    assert_eq!(sets[0].name().as_str(), "Adega");
    let barrel = ObjectPack::find("barril").unwrap();
    assert_eq!(sets[0].objects()[0].size, barrel.size());
    assert_eq!(sets[0].objects()[0].blocks_light, barrel.blocks_light());
    assert!(sets[0].brush().radius < 99.0);
}

#[tokio::test]
async fn an_existing_scatter_set_is_only_replaced_on_request() {
    let mcp = TestMcp::new().await;
    let first = json!({"name": "Adega", "objects": ["barril"]});
    mcp.server.save_scatter_set(params(first)).await.unwrap();
    let again = json!({"name": "adega", "objects": ["tocha"]});
    let message = refusal(mcp.server.save_scatter_set(params(again)).await);
    assert!(message.contains("adega"), "{message}");
    let replace = json!({"name": "adega", "objects": ["tocha"], "replace": true});
    mcp.server.save_scatter_set(params(replace)).await.unwrap();
    let sets = mcp.ports.stores.scatter_sets.list().unwrap();
    assert_eq!(sets.len(), 1);
    assert_eq!(sets[0].name().as_str(), "adega");
}

/// PNG de um mapa vazio com 2400 px no lado maior, acima do limite do documento.
fn oversized_png() -> Vec<u8> {
    let map = MapDocument::new(DocumentName::new("Grande").unwrap());
    let request = InspectionRequest {
        region: None,
        rulers: false,
        grid: false,
        lighting: false,
        max_side: 2400,
    };
    let seen = render_inspection(&map, &request, &PackRenderAssets::default());
    seen.unwrap().png
}

#[tokio::test]
async fn images_above_the_limit_are_reduced_on_import() {
    let mcp = TestMcp::new().await;
    let big = oversized_png();
    assert!(check_texture_image(&big).is_err());
    let path = file(&mcp, "grande.png", &big);
    let ask = json!({"path": path});
    let texture = parsed(mcp.server.import_texture(params(ask)).await);
    assert_eq!(texture["reduced"], true);
    assert_eq!(texture["width_px"], 2048);
    let ask = json!({"path": path, "name": "Grande", "width_cells": 4.0});
    let object = parsed(mcp.server.import_object(params(ask)).await);
    assert_eq!(object["reduced"], true);
    assert_eq!(object["size"], json!([4.0, 3.0]));
}
