use serde_json::{Value, json};

use super::*;
use crate::mcp::test_support::{TestMcp, params};
use crate::services::{
    InMemoryKitFolder, KitImportPorts, ObjectPack, ScatterSet, TexturePack, import_kit,
};

async fn listed(mcp: &TestMcp, ask: Value) -> Value {
    let text = mcp.server.list_catalog(params(ask)).await.unwrap();
    serde_json::from_str(&text).unwrap()
}

fn entries<'a>(listed: &'a Value, kind: &str) -> &'a [Value] {
    listed[kind].as_array().unwrap()
}

fn pack_png(id: &str) -> Vec<u8> {
    ObjectPack::find(id).unwrap().bytes.to_vec()
}

/// Um kit com um objeto e uma textura, guardado nos stores do servidor.
fn install_kit(mcp: &TestMcp) {
    let floor = TexturePack::find("cascalho").unwrap().bytes.to_vec();
    let folder = InMemoryKitFolder::new("Gelo")
        .with_file("trono.png", pack_png("barril"))
        .with_file("texturas/neve.png", floor);
    let stores = &mcp.ports.stores;
    let ports = KitImportPorts {
        folder: &folder,
        objects: stores.objects.as_ref(),
        textures: stores.textures.as_ref(),
        kits: stores.kits.as_ref(),
    };
    import_kit(&ports, &std::sync::atomic::AtomicBool::new(false), |_| {}).unwrap();
}

#[tokio::test]
async fn the_theme_filter_returns_only_that_theme() {
    let mcp = TestMcp::new().await;
    install_kit(&mcp);
    let found = listed(&mcp, json!({"kind": "objects", "theme": "tavern"})).await;
    let objects = entries(&found, "objects");
    let tavern = ObjectPack::all()
        .iter()
        .filter(|object| object.theme == ObjectTheme::Tavern);
    assert_eq!(objects.len(), tavern.count());
    assert!(objects.iter().all(|object| object["theme"] == "tavern"));
    assert_eq!(objects[0]["source"], "pack");
    assert!(objects[0]["size"][0].as_f64().unwrap() >= 1.0);
}

#[tokio::test]
async fn kit_and_query_filters_narrow_the_objects_and_textures() {
    let mcp = TestMcp::new().await;
    install_kit(&mcp);
    let objects = listed(&mcp, json!({"kind": "objects", "kit": "gelo"})).await;
    let objects = entries(&objects, "objects");
    assert_eq!(objects.len(), 1);
    assert_eq!(objects[0]["name"], "trono");
    assert_eq!(objects[0]["hash"].as_str().unwrap().len(), 64);
    let textures = listed(&mcp, json!({"kind": "textures", "query": "NEV"})).await;
    let textures = entries(&textures, "textures");
    assert_eq!(textures.len(), 1);
    assert_eq!(textures[0]["kit"], "Gelo");
}

#[tokio::test]
async fn the_pack_textures_come_with_their_names_and_loose_uploads_are_not_listed() {
    let mcp = TestMcp::new().await;
    let bytes = pack_png("barril");
    mcp.ports.stores.textures.import(&bytes).unwrap();
    let found = listed(&mcp, json!({"kind": "textures"})).await;
    let textures = entries(&found, "textures");
    assert_eq!(textures.len(), TexturePack::all().len());
    assert_eq!(textures[0]["id"], "pedra-lisa");
    assert_eq!(textures[0]["name"], "Pedra lisa");
}

#[tokio::test]
async fn openings_and_scatter_sets_are_listed() {
    let mcp = TestMcp::new().await;
    let openings = listed(&mcp, json!({"kind": "openings"})).await;
    let openings = entries(&openings, "openings");
    assert_eq!(openings.len(), 7);
    assert_eq!(openings[0], json!({"sprite": "door_wood", "kind": "door"}));
    let set: ScatterSet = serde_json::from_value(json!({
        "name": "Mata",
        "objects": [{"asset": {"kind": "builtin", "id": "barril"},
                     "size": {"width": 1.0, "height": 1.0},
                     "light": null, "blocks_light": false}],
        "brush": {"radius": 1.5, "density": 3, "scale_min": 60, "scale_max": 110,
                  "random_rotation": true},
    }))
    .unwrap();
    mcp.ports.stores.scatter_sets.save(set).unwrap();
    let sets = listed(&mcp, json!({"kind": "scatter_sets", "query": "mat"})).await;
    assert_eq!(entries(&sets, "scatter_sets")[0]["name"], "Mata");
}

#[tokio::test]
async fn a_filter_that_does_not_apply_to_the_kind_is_refused() {
    let mcp = TestMcp::new().await;
    for ask in [
        json!({"kind": "textures", "theme": "camp"}),
        json!({"kind": "textures", "tag": "madeira"}),
        json!({"kind": "openings", "kit": "Gelo"}),
    ] {
        let refused = mcp.server.list_catalog(params(ask.clone())).await;
        let message = refused.unwrap_err().to_string();
        assert!(message.starts_with("invalid filter"), "{ask}: {message}");
    }
}

#[tokio::test]
async fn the_preview_draws_objects_textures_and_sprites_as_one_image() {
    let mcp = TestMcp::new().await;
    install_kit(&mcp);
    let kit = listed(&mcp, json!({"kind": "objects", "kit": "Gelo"})).await;
    let hash = entries(&kit, "objects")[0]["hash"].clone();
    let ask = json!({"ids": ["barril", "pedra-lisa", "door_wood", hash]});
    let seen = mcp.server.preview_catalog(params(ask)).await.unwrap();
    let image = seen.content[0].as_image().unwrap();
    assert_eq!(image.mime_type, "image/png");
    assert!(image.data.starts_with("iVBORw0KGgo"));
    let labels = &seen.content[1].as_text().unwrap().text;
    assert!(labels.contains("Pedra lisa"), "{labels}");
}

#[tokio::test]
async fn the_preview_refuses_unknown_ids_and_wrong_counts() {
    let mcp = TestMcp::new().await;
    let unknown = mcp
        .server
        .preview_catalog(params(json!({"ids": ["dragao"]})));
    let message = unknown.await.unwrap_err().to_string();
    assert!(message.contains("\"dragao\""), "{message}");
    for ids in [Vec::new(), vec!["barril"; 121]] {
        let count = ids.len();
        let refused = mcp.server.preview_catalog(params(json!({ "ids": ids })));
        let message = refused.await.unwrap_err().to_string();
        assert!(message.contains(&format!("got {count}")), "{message}");
    }
}
