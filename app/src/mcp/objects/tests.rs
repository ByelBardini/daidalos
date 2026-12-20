use daidalos_api::library::MapId;
use daidalos_core::document::{
    ContentHash, LightRadius, LightSource, MapDocument, ObjectSize, PlacedObject,
};
use serde_json::{Value, json};

use crate::mcp::failure::ToolFailure;
use crate::mcp::test_support::{TestMcp, params};
use crate::services::{Kit, KitObject, ObjectPack};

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

async fn objects(mcp: &TestMcp, id: &str) -> Vec<PlacedObject> {
    let document = stored(mcp, id).await;
    let layers = document.layers().iter();
    layers.flat_map(|layer| layer.objects().to_vec()).collect()
}

fn pack_id(index: usize) -> &'static str {
    ObjectPack::all()[index].id
}

/// Um kit com um objeto aceso (raio 3) que faz sombra; devolve o hash.
fn lit_kit(mcp: &TestMcp) -> String {
    let hash = "cd".repeat(32);
    let light = LightSource {
        radius: LightRadius::new(3.0).unwrap(),
        ..LightSource::DEFAULT
    };
    let brazier = KitObject {
        hash: ContentHash::from_hex(&hash).unwrap(),
        name: "Braseiro".to_owned(),
        group: None,
        size: ObjectSize::new(1.0, 1.0).unwrap(),
        light: Some(light),
        blocks_light: true,
        tags: Vec::new(),
    };
    let kit = Kit {
        name: "Forja".to_owned(),
        objects: vec![brazier],
        textures: Vec::new(),
    };
    mcp.ports.stores.kits.save(kit).unwrap();
    hash
}

async fn place(mcp: &TestMcp, id: &str, list: Value) -> Result<Value, ToolFailure> {
    let ask = params(json!({ "map_id": id, "objects": list }));
    let answer = mcp.server.place_objects(ask).await?;
    Ok(serde_json::from_str(&answer).unwrap())
}

async fn edit(mcp: &TestMcp, id: &str, operations: Value) -> Result<Value, ToolFailure> {
    let ask = params(json!({ "map_id": id, "operations": operations }));
    let answer = mcp.server.edit_objects(ask).await?;
    Ok(serde_json::from_str(&answer).unwrap())
}

async fn scatter(mcp: &TestMcp, id: &str, mut ask: Value) -> Result<Value, ToolFailure> {
    ask["map_id"] = json!(id);
    let answer = mcp.server.scatter_objects(params(ask)).await?;
    Ok(serde_json::from_str(&answer).unwrap())
}

async fn two_objects(mcp: &TestMcp, id: &str) -> (Value, Value) {
    let list = json!([
        { "asset": pack_id(0), "x": 2.0, "y": 2.0 },
        { "asset": pack_id(1), "x": 6.0, "y": 2.0 },
    ]);
    let made = place(mcp, id, list).await.unwrap();
    (made["created"][0].clone(), made["created"][1].clone())
}

#[tokio::test]
async fn a_pack_object_comes_with_its_own_size_and_defaults() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let list = json!([{ "asset": pack_id(0), "x": 2.5, "y": 3.0, "rotation": 450.0,
                        "scale": 2.0, "flip_x": true, "tint": { "color": "#ff0000" } }]);
    place(&mcp, &id, list).await.unwrap();
    let object = objects(&mcp, &id).await.remove(0);
    assert_eq!(object.size, ObjectPack::all()[0].size());
    assert_eq!(object.light, ObjectPack::all()[0].light());
    assert_eq!(object.blocks_light, ObjectPack::all()[0].blocks_light());
    assert!((object.rotation.degrees() - 90.0).abs() < 1e-4);
    assert!(object.flip_x && !object.flip_y);
    assert!((object.tint.unwrap().strength.get() - 0.6).abs() < 1e-6);
}

#[tokio::test]
async fn an_unknown_asset_is_refused_citing_it_and_nothing_is_saved() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let unknown = "ab".repeat(32);
    let list = json!([
        { "asset": pack_id(0), "x": 0.0, "y": 0.0 },
        { "asset": unknown, "x": 0.0, "y": 0.0 },
    ]);
    let refused = place(&mcp, &id, list).await.unwrap_err().to_string();
    assert!(refused.starts_with("operation 1: "), "{refused}");
    assert!(refused.contains(&unknown), "{refused}");
    assert_eq!(objects(&mcp, &id).await.len(), 0);
}

#[tokio::test]
async fn a_kit_object_with_light_is_born_lit_and_can_be_placed_dark() {
    let mcp = TestMcp::new().await;
    let hash = lit_kit(&mcp);
    let id = new_map(&mcp).await;
    let list = json!([
        { "asset": hash, "x": 2.0, "y": 2.0 },
        { "asset": hash, "x": 9.0, "y": 2.0, "light": { "enabled": false },
          "blocks_light": false },
    ]);
    place(&mcp, &id, list).await.unwrap();
    let placed = objects(&mcp, &id).await;
    assert!((placed[0].light.unwrap().radius.get() - 3.0).abs() < 1e-6);
    assert!(placed[0].blocks_light);
    assert_eq!(placed[1].light, None);
    assert!(!placed[1].blocks_light);
}

#[tokio::test]
async fn objects_move_rotate_scale_mirror_and_tint() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let (first, second) = two_objects(&mcp, &id).await;
    let operations = json!([
        { "op": "move", "object_ids": [first], "x": 1.0, "y": 1.0 },
        { "op": "move", "object_ids": [second], "dx": 1.0 },
        { "op": "rotate", "object_ids": [first], "degrees": 90.0 },
        { "op": "scale", "object_ids": [first], "scale": 3.0 },
        { "op": "mirror", "object_ids": [first], "axis": "vertical" },
        { "op": "tint", "object_ids": [first], "color": "#00ff00", "strength": 0.3 },
        { "op": "set_light", "object_ids": [first], "light": { "radius": 7.0 } },
        { "op": "set_blocks_light", "object_ids": [second], "blocks_light": true },
    ]);
    edit(&mcp, &id, operations).await.unwrap();
    let placed = objects(&mcp, &id).await;
    let one = &placed[0];
    assert_eq!((one.position.x(), one.position.y()), (1.0, 1.0));
    assert!((one.rotation.degrees() - 90.0).abs() < 1e-4);
    assert!((one.scale.get() - 3.0).abs() < 1e-6 && one.flip_y);
    assert!((one.tint.unwrap().strength.get() - 0.3).abs() < 1e-6);
    assert!((one.light.unwrap().radius.get() - 7.0).abs() < 1e-6);
    assert!((placed[1].position.x() - 7.0).abs() < 1e-4 && placed[1].blocks_light);
}

#[tokio::test]
async fn turning_and_resizing_a_selection_uses_its_common_center() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let (first, second) = two_objects(&mcp, &id).await;
    let gap = |list: &[PlacedObject]| (list[0].position.x() - list[1].position.x()).abs();
    let before = objects(&mcp, &id).await;
    let operations = json!([{ "op": "rotate", "object_ids": [first, second], "by": 180.0 }]);
    edit(&mcp, &id, operations).await.unwrap();
    let after = objects(&mcp, &id).await;
    assert!(after[0].position.x() > after[1].position.x());
    assert!((after[0].rotation.degrees() - 180.0).abs() < 1e-3);
    let operations = json!([{ "op": "scale", "object_ids": [first, second], "factor": 2.0 }]);
    edit(&mcp, &id, operations).await.unwrap();
    let wide = objects(&mcp, &id).await;
    assert!(gap(&wide) > gap(&before) * 1.5);
    assert!((wide[0].scale.get() - 2.0).abs() < 1e-4);
}

#[tokio::test]
async fn grouping_gives_one_group_id_and_ungrouping_takes_the_mates() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let (first, second) = two_objects(&mcp, &id).await;
    let operations = json!([{ "op": "group", "object_ids": [first, second] }]);
    edit(&mcp, &id, operations).await.unwrap();
    let placed = objects(&mcp, &id).await;
    assert!(placed[0].group.is_some() && placed[0].group == placed[1].group);
    let operations = json!([{ "op": "ungroup", "object_ids": [first] }]);
    edit(&mcp, &id, operations).await.unwrap();
    let placed = objects(&mcp, &id).await;
    assert!(placed.iter().all(|object| object.group.is_none()));
    let alone = json!([{ "op": "group", "object_ids": [first] }]);
    let refused = edit(&mcp, &id, alone).await.unwrap_err().to_string();
    assert!(refused.contains("at least 2"), "{refused}");
}

#[tokio::test]
async fn order_duplicate_and_remove() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let (first, second) = two_objects(&mcp, &id).await;
    let operations = json!([{ "op": "to_front", "object_ids": [first] }]);
    edit(&mcp, &id, operations).await.unwrap();
    assert_eq!(json!(objects(&mcp, &id).await[1].id), first);
    let operations = json!([{ "op": "to_back", "object_ids": [first] }]);
    edit(&mcp, &id, operations).await.unwrap();
    assert_eq!(json!(objects(&mcp, &id).await[0].id), first);
    let operations = json!([{ "op": "duplicate", "object_ids": [first], "dx": 3.0, "dy": 1.0 }]);
    let made = edit(&mcp, &id, operations).await.unwrap();
    let copy = objects(&mcp, &id).await.pop().unwrap();
    assert_eq!(json!(copy.id), made["created"][0]);
    assert_eq!((copy.position.x(), copy.position.y()), (5.0, 3.0));
    let operations = json!([{ "op": "remove", "object_ids": [first, second] }]);
    edit(&mcp, &id, operations).await.unwrap();
    assert_eq!(objects(&mcp, &id).await.len(), 1);
}

#[tokio::test]
async fn a_bad_operation_is_refused_with_its_index_and_nothing_is_saved() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let (first, _) = two_objects(&mcp, &id).await;
    let before = stored(&mcp, &id).await;
    let unknown = "00000000-0000-7000-8000-0000000000ff";
    for bad in [
        json!({ "op": "move", "object_ids": [first] }),
        json!({ "op": "rotate", "object_ids": [first], "degrees": 1.0, "by": 1.0 }),
        json!({ "op": "scale", "object_ids": [first], "scale": 11.0 }),
        json!({ "op": "scale", "object_ids": [first], "factor": 0.0 }),
        json!({ "op": "tint", "object_ids": [first] }),
        json!({ "op": "remove", "object_ids": [unknown] }),
        json!({ "op": "remove", "object_ids": [] }),
    ] {
        let good = json!({ "op": "mirror", "object_ids": [first], "axis": "horizontal" });
        let refused = edit(&mcp, &id, json!([good, bad])).await;
        let refused = refused.unwrap_err().to_string();
        assert!(refused.starts_with("operation 1: "), "{refused}");
    }
    assert_eq!(stored(&mcp, &id).await, before);
}

#[tokio::test]
async fn the_same_seed_scatters_the_same_way() {
    let mcp = TestMcp::new().await;
    let ask = json!({ "objects": [pack_id(0), pack_id(1)], "path": [[1.0, 1.0], [9.0, 4.0]],
                      "density": 3, "radius": 1.0, "seed": 42 });
    let mut layouts = Vec::new();
    for _ in 0..2 {
        let id = new_map(&mcp).await;
        let made = scatter(&mcp, &id, ask.clone()).await.unwrap();
        assert_eq!(made["seed"], 42);
        let placed = objects(&mcp, &id).await;
        assert_ne!(placed.len(), 0);
        assert_eq!(made["created"].as_array().unwrap().len(), placed.len());
        let spots = placed
            .into_iter()
            .map(|one| (one.position, one.rotation, one.scale, one.asset));
        layouts.push(spots.collect::<Vec<_>>());
    }
    assert_eq!(layouts[0], layouts[1]);
}

#[tokio::test]
async fn a_saved_set_is_scattered_by_name_and_an_unknown_one_is_refused() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let save = json!({ "name": "Adega", "objects": [pack_id(2)],
                       "brush": { "scale_min": 200, "scale_max": 200 } });
    mcp.server.save_scatter_set(params(save)).await.unwrap();
    let ask = json!({ "set": "adega", "path": [[3.0, 3.0]] });
    scatter(&mcp, &id, ask).await.unwrap();
    let placed = objects(&mcp, &id).await;
    assert_ne!(placed.len(), 0);
    let doubled = |object: &PlacedObject| (object.scale.get() - 2.0).abs() < 1e-6;
    assert!(placed.iter().all(doubled));
    let ask = json!({ "set": "Floresta", "path": [[3.0, 3.0]] });
    let refused = scatter(&mcp, &id, ask).await.unwrap_err().to_string();
    assert!(refused.contains("Floresta"), "{refused}");
}

#[tokio::test]
async fn scattering_needs_one_source_and_a_path() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let spot = json!([[0.0, 0.0]]);
    for (ask, cited) in [
        (json!({ "path": spot }), "objects or set"),
        (
            json!({ "objects": [pack_id(0)], "set": "a", "path": spot }),
            "objects or set",
        ),
        (json!({ "objects": [pack_id(0)], "path": [] }), "path"),
        (json!({ "objects": [], "path": spot }), "objects"),
    ] {
        let refused = scatter(&mcp, &id, ask).await.unwrap_err().to_string();
        assert!(refused.contains(cited), "{refused}");
    }
}
