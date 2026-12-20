use std::sync::Arc;

use daidalos_api::library::MapId;
use daidalos_api::maps::{MapPreview, MapResponse, MapSummary};
use daidalos_core::document::{DocumentName, MapDocument};
use serde_json::{Value, json};

use super::*;
use crate::mcp::test_support::{TestMcp, params};
use crate::services::LibraryFailure;
use crate::test_support::ScriptedLibraryRepository;

fn parsed(reply: Result<String, ToolFailure>) -> Value {
    serde_json::from_str(&reply.unwrap()).unwrap()
}

fn refusal(reply: Result<String, ToolFailure>) -> String {
    reply.unwrap_err().to_string()
}

async fn create(mcp: &TestMcp, name: &str) -> String {
    let reply = mcp.server.create_map(params(json!({ "name": name }))).await;
    parsed(reply)["id"].as_str().unwrap().to_owned()
}

async fn update(mcp: &TestMcp, change: Value) -> Result<String, ToolFailure> {
    mcp.server.update_map(params(change)).await
}

async fn listed(mcp: &TestMcp, filter: Value) -> Vec<String> {
    let reply = parsed(mcp.server.list_maps(params(filter)).await);
    let maps = reply["maps"].as_array().unwrap();
    maps.iter()
        .map(|map| map["name"].as_str().unwrap().to_owned())
        .collect()
}

async fn folder(mcp: &TestMcp, change: Value) -> String {
    let reply = parsed(mcp.server.save_folder(params(change)).await);
    reply["id"].as_str().unwrap().to_owned()
}

async fn tags(mcp: &TestMcp) -> Value {
    parsed(mcp.server.list_tags().await)["tags"].clone()
}

#[tokio::test]
async fn a_created_map_shows_in_the_list_of_its_folder() {
    let mcp = TestMcp::new().await;
    let cellar = folder(&mcp, json!({ "name": "Porão" })).await;
    create(&mcp, "Taverna").await;
    let reply = mcp
        .server
        .create_map(params(json!({ "name": "Cripta", "folder_id": cellar })))
        .await;
    assert_eq!(parsed(reply)["folder_id"], json!(cellar));
    assert_eq!(listed(&mcp, json!({})).await, ["Taverna"]);
    assert_eq!(
        listed(&mcp, json!({ "folder_id": "root" })).await,
        ["Taverna"]
    );
    assert_eq!(
        listed(&mcp, json!({ "folder_id": cellar })).await,
        ["Cripta"]
    );
}

#[tokio::test]
async fn maps_are_found_by_name_and_by_tag_in_the_asked_order() {
    let mcp = TestMcp::new().await;
    let tower = create(&mcp, "Torre").await;
    create(&mcp, "Ponte").await;
    update(&mcp, json!({ "map_id": tower, "tags": ["Chefe"] }))
        .await
        .unwrap();
    assert_eq!(listed(&mcp, json!({ "search": "pon" })).await, ["Ponte"]);
    assert_eq!(listed(&mcp, json!({ "tag": "chefe" })).await, ["Torre"]);
    assert_eq!(
        listed(&mcp, json!({ "sort": "name" })).await,
        ["Ponte", "Torre"]
    );
}

#[tokio::test]
async fn two_filters_or_an_unknown_tag_are_refused_citing_them() {
    let mcp = TestMcp::new().await;
    let both = json!({ "search": "a", "tag": "b" });
    let message = refusal(mcp.server.list_maps(params(both)).await);
    assert!(
        message.contains("one of folder_id, tag or search"),
        "{message}"
    );
    let missing = json!({ "tag": "Nada" });
    let message = refusal(mcp.server.list_maps(params(missing)).await);
    assert!(message.contains(r#"tag "Nada""#), "{message}");
}

#[tokio::test]
async fn renaming_to_a_blank_name_is_refused_citing_it() {
    let mcp = TestMcp::new().await;
    let id = create(&mcp, "Taverna").await;
    let message = refusal(update(&mcp, json!({ "map_id": id, "name": "   " })).await);
    assert!(message.contains(r#"invalid name "   ""#), "{message}");
    assert!(message.contains("got 0"), "{message}");
    assert_eq!(listed(&mcp, json!({})).await, ["Taverna"]);
}

#[tokio::test]
async fn moving_to_a_missing_folder_is_not_found_and_changes_nothing() {
    let mcp = TestMcp::new().await;
    let id = create(&mcp, "Taverna").await;
    let change = json!({ "map_id": id, "name": "Outra", "folder_id": "nao-existe" });
    let message = refusal(update(&mcp, change).await);
    assert!(
        message.contains(r#"folder_id "nao-existe": not found"#),
        "{message}"
    );
    assert_eq!(listed(&mcp, json!({})).await, ["Taverna"]);
}

#[tokio::test]
async fn an_update_with_nothing_to_change_is_refused() {
    let mcp = TestMcp::new().await;
    let id = create(&mcp, "Taverna").await;
    let message = refusal(update(&mcp, json!({ "map_id": id })).await);
    assert!(
        message.contains("name, folder_id, duplicate or tags"),
        "{message}"
    );
}

#[tokio::test]
async fn updating_a_missing_map_creates_no_tag() {
    let mcp = TestMcp::new().await;
    let change = json!({ "map_id": "m-9", "tags": ["Chefe"] });
    let message = refusal(update(&mcp, change).await);
    assert!(message.contains(r#"map_id "m-9": not found"#), "{message}");
    assert_eq!(tags(&mcp).await, json!([]));
}

#[tokio::test]
async fn a_new_tag_is_created_once_whatever_the_letter_case() {
    let mcp = TestMcp::new().await;
    let first = create(&mcp, "Um").await;
    let second = create(&mcp, "Dois").await;
    let reply = update(
        &mcp,
        json!({ "map_id": first, "tags": ["Sessão", "SESSÃO"] }),
    )
    .await;
    assert_eq!(parsed(reply)["tags"], json!(["Sessão"]));
    update(&mcp, json!({ "map_id": second, "tags": ["sessão"] }))
        .await
        .unwrap();
    let all = tags(&mcp).await;
    assert_eq!(all.as_array().unwrap().len(), 1);
    assert_eq!(all[0]["map_count"], json!(2));
}

#[tokio::test]
async fn too_many_tags_are_refused_before_any_is_created() {
    let mcp = TestMcp::new().await;
    let id = create(&mcp, "Um").await;
    let many: Vec<String> = (0..21).map(|index| format!("t{index}")).collect();
    let message = refusal(update(&mcp, json!({ "map_id": id, "tags": many })).await);
    assert!(message.contains("got 21"), "{message}");
    assert_eq!(tags(&mcp).await, json!([]));
}

#[tokio::test]
async fn duplicating_applies_the_other_changes_to_the_copy() {
    let mcp = TestMcp::new().await;
    let id = create(&mcp, "Taverna").await;
    let change = json!({ "map_id": id, "duplicate": true, "name": "Taverna 2" });
    let copy = parsed(update(&mcp, change).await);
    assert_ne!(copy["id"], json!(id));
    assert_eq!(
        listed(&mcp, json!({ "sort": "name" })).await,
        ["Taverna", "Taverna 2"]
    );
}

#[tokio::test]
async fn a_map_moves_into_a_folder_and_back_to_the_root() {
    let mcp = TestMcp::new().await;
    let id = create(&mcp, "Taverna").await;
    let cellar = folder(&mcp, json!({ "name": "Porão" })).await;
    let moved = update(&mcp, json!({ "map_id": id, "folder_id": cellar })).await;
    assert_eq!(parsed(moved)["folder_id"], json!(cellar));
    let back = update(&mcp, json!({ "map_id": id, "folder_id": "root" })).await;
    assert_eq!(parsed(back)["folder_id"], Value::Null);
}

fn scripted_map(version: u64) -> MapResponse {
    let document = MapDocument::new(DocumentName::new("Cripta").unwrap());
    MapResponse {
        summary: MapSummary {
            id: MapId::new("m-1"),
            name: document.name().clone(),
            folder_id: None,
            doc_version: version,
            created_at: daidalos_api::library::UnixMillis::new(1),
            updated_at: daidalos_api::library::UnixMillis::new(2),
            tags: Vec::new(),
            preview: MapPreview::of(&document),
        },
        document,
    }
}

#[tokio::test]
async fn a_rename_that_loses_the_race_reads_again_and_retries() {
    let library = Arc::new(
        ScriptedLibraryRepository::default()
            .with_get_map(Ok(scripted_map(1)))
            .with_get_map(Ok(scripted_map(1)))
            .with_rename_map(Err(LibraryFailure::VersionConflict))
            .with_get_map(Ok(scripted_map(2)))
            .with_rename_map(Ok(scripted_map(3).summary))
            .with_get_map(Ok(scripted_map(3))),
    );
    let mcp = TestMcp::over(library).await;
    let reply = update(&mcp, json!({ "map_id": "m-1", "name": "Nova" })).await;
    assert_eq!(parsed(reply)["doc_version"], json!(3));
}

#[tokio::test]
async fn a_rename_gives_up_after_three_conflicts() {
    let mut library = ScriptedLibraryRepository::default().with_get_map(Ok(scripted_map(1)));
    for _ in 0..3 {
        library = library
            .with_get_map(Ok(scripted_map(1)))
            .with_rename_map(Err(LibraryFailure::VersionConflict));
    }
    let mcp = TestMcp::over(Arc::new(library)).await;
    let message = refusal(update(&mcp, json!({ "map_id": "m-1", "name": "Nova" })).await);
    assert!(message.contains("changed elsewhere"), "{message}");
}

#[tokio::test]
async fn folders_are_created_renamed_and_moved() {
    let mcp = TestMcp::new().await;
    let outer = folder(&mcp, json!({ "name": "Campanha" })).await;
    let inner = folder(&mcp, json!({ "name": "Ato", "parent_id": outer })).await;
    let change = json!({ "folder_id": inner, "name": "Ato 1", "parent_id": "root" });
    folder(&mcp, change).await;
    let reply = parsed(mcp.server.list_folders().await);
    let moved = reply["folders"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["id"] == json!(inner))
        .unwrap();
    assert_eq!(moved["name"], json!("Ato 1"));
    assert_eq!(moved["parent_id"], Value::Null);
}

#[tokio::test]
async fn a_folder_without_a_name_or_moved_into_itself_is_refused() {
    let mcp = TestMcp::new().await;
    let message = refusal(mcp.server.save_folder(params(json!({}))).await);
    assert!(
        message.contains("expected a name for a new folder"),
        "{message}"
    );
    let outer = folder(&mcp, json!({ "name": "Campanha" })).await;
    let change = json!({ "folder_id": outer, "parent_id": outer });
    let message = refusal(mcp.server.save_folder(params(change)).await);
    assert!(message.contains("cannot move into itself"), "{message}");
}

#[tokio::test]
async fn a_trashed_map_is_listed_and_restored() {
    let mcp = TestMcp::new().await;
    let id = create(&mcp, "Taverna").await;
    let item = json!({ "kind": "map", "id": id });
    mcp.server.trash_item(params(item.clone())).await.unwrap();
    assert_eq!(listed(&mcp, json!({})).await, Vec::<String>::new());
    let trash = parsed(mcp.server.list_trash().await);
    assert_eq!(trash["items"][0]["id"], json!(id));
    assert_eq!(trash["items"][0]["name"], json!("Taverna"));
    let restored = mcp.server.restore_item(params(item)).await;
    assert_eq!(parsed(restored)["restored_to"], json!("original"));
    assert_eq!(listed(&mcp, json!({})).await, ["Taverna"]);
}

#[tokio::test]
async fn a_trashed_folder_leaves_the_folder_list() {
    let mcp = TestMcp::new().await;
    let cellar = folder(&mcp, json!({ "name": "Porão" })).await;
    let item = json!({ "kind": "folder", "id": cellar });
    mcp.server.trash_item(params(item)).await.unwrap();
    assert_eq!(
        parsed(mcp.server.list_folders().await)["folders"],
        json!([])
    );
}

#[tokio::test]
async fn trashing_or_restoring_what_is_not_there_cites_it() {
    let mcp = TestMcp::new().await;
    let item = json!({ "kind": "folder", "id": "f-9" });
    let message = refusal(mcp.server.trash_item(params(item.clone())).await);
    assert!(message.contains(r#"folder "f-9": not found"#), "{message}");
    let message = refusal(mcp.server.restore_item(params(item)).await);
    assert!(message.contains(r#"folder "f-9": not found"#), "{message}");
}

#[test]
fn an_unknown_parameter_is_refused() {
    let refused = serde_json::from_value::<CreateMap>(json!({ "name": "a", "color": "red" }));
    let message = refused.unwrap_err().to_string();
    assert!(message.contains("unknown field `color`"), "{message}");
}

#[tokio::test]
async fn no_tool_destroys_anything_for_good() {
    let mcp = TestMcp::new().await;
    let listed = mcp.server.tools.list_all();
    let names: Vec<&str> = listed.iter().map(|tool| tool.name.as_ref()).collect();
    for expected in [
        "list_maps",
        "create_map",
        "update_map",
        "list_folders",
        "save_folder",
        "list_tags",
        "list_trash",
        "trash_item",
        "restore_item",
    ] {
        assert!(names.contains(&expected), "{expected} in {names:?}");
    }
    for forbidden in ["purge", "empty", "delete_tag", "rename_tag", "remove_kit"] {
        assert!(
            !names.iter().any(|name| name.contains(forbidden)),
            "{forbidden} in {names:?}"
        );
    }
}
