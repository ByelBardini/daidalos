use daidalos_api::library::MapId;
use daidalos_core::document::{AreaFill, FloorGeometry, Layer, MapDocument, Paint, TextureRef};
use serde_json::{Value, json};

use crate::mcp::failure::ToolFailure;
use crate::mcp::test_support::{TestMcp, params};
use crate::services::ObjectPack;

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

fn floor_items(document: &MapDocument) -> Vec<AreaFill> {
    let all = document.layers().iter().flat_map(Layer::shapes);
    all.cloned().collect()
}

async fn paint(mcp: &TestMcp, id: &str, items: Value) -> Result<Value, ToolFailure> {
    let ask = params(json!({ "map_id": id, "items": items }));
    let answer = mcp.server.paint_floor(ask).await?;
    Ok(serde_json::from_str(&answer).unwrap())
}

async fn erase(mcp: &TestMcp, id: &str, operations: Value) -> Result<Value, ToolFailure> {
    let ask = params(json!({ "map_id": id, "operations": operations }));
    let answer = mcp.server.erase_floor(ask).await?;
    Ok(serde_json::from_str(&answer).unwrap())
}

#[tokio::test]
async fn a_rect_with_a_pack_texture_lands_on_the_floor_layer() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let rect = json!([{ "shape": "rect", "x": 1, "y": 2, "width": 3, "height": 4,
        "fill": { "texture": "pedra-lisa", "scale": 2, "rotation": 90, "offset": [1, 0] },
        "stroke": { "paint": { "color": "#000000" } } }]);
    let answer = paint(&mcp, &id, rect).await.unwrap();
    let items = floor_items(&stored(&mcp, &id).await);
    assert_eq!(answer["created"][0], json!(items[0].id()));
    let bounds = items[0].bounds();
    assert_eq!((bounds.min().x(), bounds.max().y()), (1.0, 6.0));
    assert!(matches!(
        items[0].fill(),
        Some(Paint::Texture {
            texture: TextureRef::Builtin { .. },
            ..
        })
    ));
    assert!(items[0].stroke().is_some());
}

#[tokio::test]
async fn an_imported_texture_is_accepted_by_its_hash() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let image = mcp.ports.stores.textures.import(ObjectPack::all()[0].bytes);
    let hash = image.unwrap().hash;
    let brush = json!([{ "shape": "brush", "points": [[0, 0], [3, 0]], "width": 1,
        "fill": { "texture": hash.as_str() } }]);
    paint(&mcp, &id, brush).await.unwrap();
    let items = floor_items(&stored(&mcp, &id).await);
    assert!(matches!(
        items[0].fill(),
        Some(Paint::Texture {
            texture: TextureRef::Upload { .. },
            ..
        })
    ));
}

#[tokio::test]
async fn every_shape_kind_is_painted_in_order() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let color = json!({ "color": "#336699" });
    let all = json!([
        { "shape": "ellipse", "x": 2, "y": 2, "radius_x": 1, "radius_y": 2, "fill": color },
        { "shape": "polygon", "points": [[0, 0], [3, 0], [0, 3]], "fill": color },
    ]);
    let answer = paint(&mcp, &id, all).await.unwrap();
    let ids: Vec<Value> = floor_items(&stored(&mcp, &id).await)
        .iter()
        .map(|item| json!(item.id()))
        .collect();
    assert_eq!(answer["created"], json!(ids));
}

#[tokio::test]
async fn repeated_cells_become_one_item_without_repetition() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let cells = json!([{ "shape": "cells", "cells": [[0, 0], [1, 0], [0, 0]],
        "fill": { "color": "#336699" } }]);
    paint(&mcp, &id, cells).await.unwrap();
    let items = floor_items(&stored(&mcp, &id).await);
    assert_eq!(items.len(), 1);
    let cells = match items[0].geometry() {
        FloorGeometry::Cells(set) => set.cells().len(),
        FloorGeometry::Shape(_) | FloorGeometry::Brush(_) => 0,
    };
    assert_eq!(cells, 2);
}

#[tokio::test]
async fn an_unknown_texture_or_a_bad_paint_is_refused_and_nothing_is_saved() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let good = json!({ "shape": "cells", "cells": [[0, 0]], "fill": { "color": "#336699" } });
    for (fill, expected) in [
        (json!({ "texture": "lava" }), "invalid texture \"lava\""),
        (json!({ "texture": "ab".repeat(32) }), "invalid texture"),
        (json!({}), "exactly one of color and texture"),
        (
            json!({ "color": "#336699", "scale": 2 }),
            "only with texture",
        ),
        (json!({ "color": "blue" }), "invalid color \"blue\""),
    ] {
        let bad = json!({ "shape": "cells", "cells": [[1, 1]], "fill": fill });
        let refused = paint(&mcp, &id, json!([good, bad])).await.unwrap_err();
        let refused = refused.to_string();
        assert!(refused.starts_with("operation 1: "), "{refused}");
        assert!(refused.contains(expected), "{refused}");
    }
    assert_eq!(floor_items(&stored(&mcp, &id).await), Vec::new());
}

#[tokio::test]
async fn a_shape_without_fill_or_stroke_is_refused() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let bare = json!([{ "shape": "rect", "x": 0, "y": 0, "width": 1, "height": 1 }]);
    let refused = paint(&mcp, &id, bare).await.unwrap_err().to_string();
    assert!(refused.contains("invisible"), "{refused}");
}

#[tokio::test]
async fn painting_on_a_walls_layer_is_refused() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let document = stored(&mcp, &id).await;
    let walls = document.layers()[1].id();
    let ask = params(json!({ "map_id": id, "layer_id": walls, "items": [
        { "shape": "cells", "cells": [[0, 0]], "fill": { "color": "#336699" } }] }));
    let refused = mcp.server.paint_floor(ask).await.unwrap_err().to_string();
    assert!(refused.contains("floor"), "{refused}");
}

#[tokio::test]
async fn a_cut_clips_only_what_it_touches_and_remove_takes_the_item() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let fill = json!({ "color": "#336699" });
    let two = json!([
        { "shape": "rect", "x": 0, "y": 0, "width": 2, "height": 2, "fill": fill },
        { "shape": "rect", "x": 8, "y": 8, "width": 2, "height": 2, "fill": fill },
    ]);
    let created = paint(&mcp, &id, two).await.unwrap()["created"].clone();
    let cut = json!([{ "op": "cut", "points": [[1, 1]], "width": 0.5 }]);
    let answer = erase(&mcp, &id, cut).await.unwrap();
    assert_eq!(answer["cut"], json!([created[0]]));
    let items = floor_items(&stored(&mcp, &id).await);
    assert_eq!(items[0].erasures().len(), 1);
    assert_eq!(items[1].erasures(), []);
    let remove = json!([{ "op": "remove", "shape_ids": [created[1]] }]);
    let answer = erase(&mcp, &id, remove).await.unwrap();
    assert_eq!(answer["removed"], json!([created[1]]));
    assert_eq!(floor_items(&stored(&mcp, &id).await).len(), 1);
}

#[tokio::test]
async fn erasing_an_unknown_item_or_cutting_a_walls_layer_is_refused() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let unknown = "00000000-0000-7000-8000-00000000ffff";
    let remove = json!([{ "op": "remove", "shape_ids": [unknown] }]);
    let refused = erase(&mcp, &id, remove).await.unwrap_err().to_string();
    assert!(refused.contains(unknown), "{refused}");
    let walls = stored(&mcp, &id).await.layers()[1].id();
    let cut = json!([{ "op": "cut", "layer_id": walls, "points": [[1, 1]], "width": 1 }]);
    let refused = erase(&mcp, &id, cut).await.unwrap_err().to_string();
    assert!(refused.contains("floor layer"), "{refused}");
}
