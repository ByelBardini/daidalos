use daidalos_api::library::MapId;
use daidalos_core::document::{
    Layer, MapDocument, OpeningKind, OpeningSprite, Paint, Wall, WallThickness,
};
use serde_json::{Value, json};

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

async fn walls(mcp: &TestMcp, id: &str, operations: Value) -> Result<Value, ToolFailure> {
    let ask = params(json!({ "map_id": id, "operations": operations }));
    let answer = mcp.server.edit_walls(ask).await?;
    Ok(serde_json::from_str(&answer).unwrap())
}

async fn openings(mcp: &TestMcp, id: &str, operations: Value) -> Result<Value, ToolFailure> {
    let ask = params(json!({ "map_id": id, "operations": operations }));
    let answer = mcp.server.edit_openings(ask).await?;
    Ok(serde_json::from_str(&answer).unwrap())
}

fn only_wall(document: &MapDocument) -> Wall {
    let mut all = document.layers().iter().flat_map(Layer::walls);
    let wall = all.next().unwrap().clone();
    assert!(all.next().is_none());
    wall
}

/// Um mapa com uma parede em L: 6 células para a direita e 1 para baixo.
async fn walled(mcp: &TestMcp) -> String {
    let id = new_map(mcp).await;
    let add = json!([{ "op": "add", "points": [[0, 0], [6, 0], [6, 1]] }]);
    walls(mcp, &id, add).await.unwrap();
    id
}

async fn refusal_of_opening(mcp: &TestMcp, id: &str, operation: Value) -> String {
    let before = stored(mcp, id).await;
    let refused = openings(mcp, id, json!([operation])).await.unwrap_err();
    assert_eq!(stored(mcp, id).await, before);
    refused.to_string()
}

#[tokio::test]
async fn a_wall_takes_the_editor_defaults_and_changes_only_what_is_given() {
    let mcp = TestMcp::new().await;
    let id = walled(&mcp).await;
    let wall = only_wall(&stored(&mcp, &id).await);
    assert_eq!(wall.thickness(), WallThickness::DEFAULT);
    assert!(matches!(wall.paint(), Paint::Solid(_)));
    let change = json!([{ "op": "change", "wall_id": wall.id(), "thickness": 0.5 }]);
    walls(&mcp, &id, change).await.unwrap();
    let thicker = only_wall(&stored(&mcp, &id).await);
    assert!((thicker.thickness().get() - 0.5).abs() < f32::EPSILON);
    assert_eq!(thicker.points(), wall.points());
    let remove = json!([{ "op": "remove", "wall_id": wall.id() }]);
    walls(&mcp, &id, remove).await.unwrap();
    let document = stored(&mcp, &id).await;
    assert!(
        document
            .layers()
            .iter()
            .all(|layer| layer.walls().is_empty())
    );
}

#[tokio::test]
async fn a_closed_wall_with_two_points_is_refused_with_the_operation_index() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let operations = json!([
        { "op": "add", "points": [[0, 0], [1, 0]] },
        { "op": "add", "points": [[0, 0], [1, 0]], "closed": true },
    ]);
    let refused = walls(&mcp, &id, operations).await.unwrap_err().to_string();
    assert_eq!(
        refused,
        "operation 1: closed wall must have >= 3 distinct points, got 2"
    );
    let document = stored(&mcp, &id).await;
    assert!(
        document
            .layers()
            .iter()
            .all(|layer| layer.walls().is_empty())
    );
}

#[tokio::test]
async fn a_wall_on_a_floor_layer_is_refused() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let add = json!([{ "op": "add", "layer_id": FLOOR, "points": [[0, 0], [1, 0]] }]);
    let refused = walls(&mcp, &id, add).await.unwrap_err().to_string();
    assert!(refused.contains("walls"), "{refused}");
}

#[tokio::test]
async fn a_door_at_a_point_on_the_wall_goes_to_the_segment_there() {
    let mcp = TestMcp::new().await;
    let id = walled(&mcp).await;
    let add = json!([
        { "op": "add", "x": 3, "y": 0.3, "kind": "door" },
        { "op": "add", "x": 6, "y": 0.5, "kind": "window", "width": 0.5 },
    ]);
    let answer = openings(&mcp, &id, add).await.unwrap();
    assert_eq!(answer["created"].as_array().unwrap().len(), 2);
    let wall = only_wall(&stored(&mcp, &id).await);
    assert_eq!(wall.openings().len(), 2);
    let (door, window) = (&wall.openings()[0], &wall.openings()[1]);
    assert_eq!((door.segment, door.kind), (0, OpeningKind::Door));
    assert!((door.center.get() - 0.5).abs() < 1e-4);
    assert_eq!(
        (window.segment, window.sprite),
        (1, OpeningSprite::WindowGlass)
    );
}

#[tokio::test]
async fn an_opening_changes_looks_and_width_and_is_removed() {
    let mcp = TestMcp::new().await;
    let id = walled(&mcp).await;
    let add = json!([{ "op": "add", "x": 3, "y": 0, "kind": "door" }]);
    let door = openings(&mcp, &id, add).await.unwrap()["created"][0].clone();
    let change = json!([{ "op": "change", "opening_id": door, "width": 2,
        "sprite": "door_double", "open": true, "flip_x": true, "flip_y": true }]);
    openings(&mcp, &id, change).await.unwrap();
    let changed = only_wall(&stored(&mcp, &id).await).openings()[0].clone();
    assert_eq!(changed.sprite, OpeningSprite::DoorDouble);
    assert!(changed.open && changed.flip_x && changed.flip_y);
    assert!((changed.width.get() - 2.0).abs() < f32::EPSILON);
    let remove = json!([{ "op": "remove", "opening_id": door }]);
    openings(&mcp, &id, remove).await.unwrap();
    assert_eq!(only_wall(&stored(&mcp, &id).await).openings(), []);
}

#[tokio::test]
async fn a_door_far_from_any_wall_is_refused_citing_the_point() {
    let mcp = TestMcp::new().await;
    let id = walled(&mcp).await;
    let far = json!({ "op": "add", "x": 3, "y": 2, "kind": "door" });
    let refused = refusal_of_opening(&mcp, &id, far).await;
    assert!(
        refused.starts_with("operation 0: invalid point [3.0, 2.0]: expected a wall within"),
        "{refused}"
    );
}

#[tokio::test]
async fn a_door_wider_than_the_segment_or_over_another_is_refused() {
    let mcp = TestMcp::new().await;
    let id = walled(&mcp).await;
    let wide = json!({ "op": "add", "x": 6, "y": 0.5, "kind": "door", "width": 2 });
    let refused = refusal_of_opening(&mcp, &id, wide).await;
    assert!(refused.contains("2 cell wide"), "{refused}");
    let first = json!([{ "op": "add", "x": 3, "y": 0, "kind": "door" }]);
    openings(&mcp, &id, first).await.unwrap();
    let over = json!({ "op": "add", "x": 3.5, "y": 0, "kind": "door" });
    let refused = refusal_of_opening(&mcp, &id, over).await;
    assert!(refused.contains("in the way"), "{refused}");
}

#[tokio::test]
async fn an_open_window_and_a_sprite_of_the_other_kind_are_refused() {
    let mcp = TestMcp::new().await;
    let id = walled(&mcp).await;
    let open = json!({ "op": "add", "x": 3, "y": 0, "kind": "window", "open": true });
    let refused = refusal_of_opening(&mcp, &id, open).await;
    assert!(
        refused.contains("is a window: open must be false"),
        "{refused}"
    );
    let wrong = json!({ "op": "add", "x": 3, "y": 0, "kind": "window", "sprite": "door_wood" });
    let refused = refusal_of_opening(&mcp, &id, wrong).await;
    assert!(refused.contains("needs a Window sprite"), "{refused}");
}

#[test]
fn an_unknown_field_in_an_opening_is_refused() {
    let typo = json!({ "map_id": "m", "operations": [
        { "op": "add", "x": 0, "y": 0, "kind": "door", "widht": 2 }] });
    let refused = serde_json::from_value::<super::EditOpenings>(typo);
    assert!(refused.unwrap_err().to_string().contains("widht"));
}
