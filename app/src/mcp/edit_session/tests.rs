use daidalos_api::maps::CreateMapRequest;
use daidalos_core::document::LayerName;
use daidalos_core::library::MapName;
use serde_json::Value;
use tokio::runtime::Handle;

use super::*;
use crate::mcp::test_support::{TestMcp, params};

async fn new_map(mcp: &TestMcp) -> MapId {
    let request = CreateMapRequest {
        name: MapName::new("Cripta").unwrap(),
        folder_id: None,
    };
    mcp.ports.library.create_map(&request).await.unwrap().id
}

async fn stored(mcp: &TestMcp, id: &MapId) -> (u64, MapDocument) {
    let map = mcp.ports.library.get_map(id).await.unwrap();
    (map.summary.doc_version, map.document)
}

fn rename(id: LayerId, name: &str) -> EditCommand {
    let name = LayerName::new(name).unwrap();
    EditCommand::RenameLayer { id, name }
}

fn names(document: &MapDocument) -> Vec<&str> {
    let layers = document.layers().iter();
    layers.map(|layer| layer.name().as_str()).collect()
}

/// Grava por fora, como o app aberto faria, de dentro do `build`.
fn write_outside(mcp: &TestMcp, id: &MapId, command: &EditCommand) {
    tokio::task::block_in_place(|| {
        Handle::current().block_on(async {
            let (version, mut document) = stored(mcp, id).await;
            command.clone().apply(&mut document).unwrap();
            let request = SaveMapDocumentRequest::new(version, document);
            let library = &mcp.ports.library;
            library.save_map_document(id, &request).await.unwrap();
        });
    });
}

async fn undo(mcp: &TestMcp, id: &MapId) -> Value {
    let ask = params(json!({ "map_id": id.as_str() }));
    serde_json::from_str(&mcp.server.undo_edit(ask).await.unwrap()).unwrap()
}

#[tokio::test]
async fn one_call_with_three_commands_saves_one_version() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let (before, _) = stored(&mcp, &id).await;
    let commands = vec![
        rename(LayerId::FIRST, "A"),
        rename(LayerId::SECOND, "B"),
        rename(LayerId::THIRD, "C"),
    ];
    let edited = mcp
        .server
        .sessions
        .edit(&id, |_| Ok(commands.clone()))
        .await;
    let (after, document) = stored(&mcp, &id).await;
    assert_eq!(edited.unwrap().doc_version, after);
    assert_eq!(after, before + 1);
    assert_eq!(names(&document)[..3], ["A", "B", "C"]);
}

#[tokio::test]
async fn a_refused_command_in_the_middle_saves_nothing() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let before = stored(&mcp, &id).await;
    let missing = LayerId::from_uuid(Uuid::from_u128(999));
    let commands = [rename(LayerId::FIRST, "A"), rename(missing, "B")];
    let refused = mcp
        .server
        .sessions
        .edit(&id, |_| Ok(commands.to_vec()))
        .await
        .unwrap_err();
    assert!(
        refused.to_string().contains(&missing.to_string()),
        "{refused}"
    );
    assert_eq!(stored(&mcp, &id).await, before);
}

#[tokio::test]
async fn an_empty_edit_saves_nothing() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let (before, _) = stored(&mcp, &id).await;
    let edited = mcp.server.sessions.edit(&id, |_| Ok(Vec::new())).await;
    assert!(!edited.unwrap().changed);
    assert_eq!(stored(&mcp, &id).await.0, before);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_between_reading_and_saving_is_reapplied_on_top() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let mut calls = 0;
    let edit = mcp.server.sessions.edit(&id, |_| {
        calls += 1;
        if calls == 1 {
            write_outside(&mcp, &id, &rename(LayerId::SECOND, "Fora"));
        }
        Ok(vec![rename(LayerId::FIRST, "Dentro")])
    });
    edit.await.unwrap();
    let (_, document) = stored(&mcp, &id).await;
    assert_eq!(names(&document)[..2], ["Dentro", "Fora"]);
    assert_eq!(calls, 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn three_conflicts_in_a_row_give_up() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let mut calls = 0;
    let edit = mcp.server.sessions.edit(&id, |_| {
        calls += 1;
        write_outside(
            &mcp,
            &id,
            &rename(LayerId::SECOND, &format!("Fora {calls}")),
        );
        Ok(vec![rename(LayerId::FIRST, "Dentro")])
    });
    let refused = edit.await.unwrap_err();
    assert!(refused.to_string().contains("3 attempts"), "{refused}");
    assert_eq!(calls, 3);
    assert_eq!(names(&stored(&mcp, &id).await.1)[..2], ["Chão", "Fora 3"]);
}

#[tokio::test]
async fn undo_brings_back_the_exact_document_one_call_at_a_time() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let (_, original) = stored(&mcp, &id).await;
    for name in ["A", "B"] {
        let command = rename(LayerId::FIRST, name);
        let edit = mcp.server.sessions.edit(&id, |_| Ok(vec![command.clone()]));
        edit.await.unwrap();
    }
    assert_eq!(undo(&mcp, &id).await["undone"], true);
    assert_eq!(names(&stored(&mcp, &id).await.1)[0], "A");
    assert_eq!(undo(&mcp, &id).await["undone"], true);
    assert_eq!(stored(&mcp, &id).await.1, original);
    assert_eq!(undo(&mcp, &id).await["reason"], "nothing to undo");
}

#[tokio::test(flavor = "multi_thread")]
async fn undo_after_an_outside_change_undoes_nothing() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let edit = mcp
        .server
        .sessions
        .edit(&id, |_| Ok(vec![rename(LayerId::FIRST, "A")]));
    edit.await.unwrap();
    write_outside(&mcp, &id, &rename(LayerId::SECOND, "Fora"));
    let before = stored(&mcp, &id).await;
    assert_eq!(undo(&mcp, &id).await["undone"], false);
    assert_eq!(stored(&mcp, &id).await, before);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_edit_after_an_outside_change_forgets_the_older_steps() {
    let mcp = TestMcp::new().await;
    let id = new_map(&mcp).await;
    let sessions = &mcp.server.sessions;
    let first = sessions.edit(&id, |_| Ok(vec![rename(LayerId::FIRST, "A")]));
    first.await.unwrap();
    write_outside(&mcp, &id, &rename(LayerId::SECOND, "Fora"));
    let second = sessions.edit(&id, |_| Ok(vec![rename(LayerId::THIRD, "C")]));
    second.await.unwrap();
    assert_eq!(undo(&mcp, &id).await["undone"], true);
    assert_eq!(undo(&mcp, &id).await["undone"], false);
    assert_eq!(names(&stored(&mcp, &id).await.1)[..2], ["A", "Fora"]);
}

#[tokio::test]
async fn an_unknown_map_is_refused_citing_the_id() {
    let mcp = TestMcp::new().await;
    let id = MapId::new("nope");
    let refused = mcp.server.sessions.edit(&id, |_| Ok(Vec::new())).await;
    let message = refused.unwrap_err().to_string();
    assert!(
        message.starts_with(r#"map_id "nope": not found"#),
        "{message}"
    );
}

#[test]
fn a_draft_carries_the_operation_index_of_a_locked_layer() {
    let document = MapDocument::new(daidalos_core::document::DocumentName::new("X").unwrap());
    let lock = EditCommand::SetLayerLocked {
        id: LayerId::FIFTH,
        locked: true,
    };
    let note = EditCommand::AddNotes {
        layer: LayerId::FIFTH,
        notes: Vec::new(),
    };
    let refused = Draft::of_operations(&document, &[lock, note], |draft, command| {
        draft.apply(command.clone())
    });
    let message = refused.unwrap_err().to_string();
    assert!(
        message.starts_with(r#"operation 1: layer "Notas""#),
        "{message}"
    );
    assert!(message.contains("set_locked"), "{message}");
}

#[test]
fn an_id_that_is_not_a_uuid_is_refused() {
    let refused = layer_id("floor").unwrap_err().to_string();
    assert!(
        refused.starts_with(r#"invalid layer_id "floor""#),
        "{refused}"
    );
}
