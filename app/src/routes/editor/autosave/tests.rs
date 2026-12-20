//! A recarga quando outro processo grava o mapa aberto.

use std::sync::Arc;
use std::time::Duration;

use daidalos_api::library::{MapId, UnixMillis};
use daidalos_api::maps::{MapPreview, MapResponse, MapSummary};
use daidalos_core::commands::EditCommand;
use daidalos_core::document::{DocumentName, LayerId, MapDocument};
use daidalos_core::library::MapName;
use dioxus::core::ScopeId;
use dioxus::prelude::*;
use tokio::time::Instant;

use super::{holds_unsaved, reloads, reopened};
use crate::editor::map_editing::MapEditing;
use crate::routes::Route;
use crate::routes::routed_test_app::RoutedApp;
use crate::services::LibraryFailure;
use crate::state::{ExternalChanges, MapAutosave};
use crate::test_support::{LibraryCall, ScriptedLibraryRepository};

fn blank() -> MapDocument {
    MapDocument::new(DocumentName::new("Cripta").expect("valid name"))
}

/// O mapa `m1` na versão `doc_version` com o fundo `background`.
fn crypt(doc_version: u64, background: &str) -> MapResponse {
    let mut json = serde_json::to_value(blank()).expect("the document serializes");
    json["background"] = serde_json::Value::from(background);
    let document: MapDocument = serde_json::from_value(json).expect("a valid document");
    MapResponse {
        summary: MapSummary {
            id: MapId::new("m1"),
            preview: MapPreview::of(&document),
            name: MapName::new("Cripta").expect("valid name"),
            folder_id: None,
            doc_version,
            created_at: UnixMillis::new(0),
            updated_at: UnixMillis::new(0),
            tags: Vec::new(),
        },
        document,
    }
}

/// O editor roteado em `/maps/m1` já aberto, e o sinal de gravação de fora.
async fn opened(library: Arc<ScriptedLibraryRepository>) -> (RoutedApp, Signal<u64>) {
    let editor = Route::Editor {
        id: "m1".to_owned(),
    };
    let mut app = RoutedApp::at(editor, library);
    let changes = app.dom.in_scope(ScopeId::ROOT, || Signal::new(0_u64));
    app.dom.provide_root_context(ExternalChanges(changes));
    app.mount();
    app.settle().await;
    (app, changes)
}

async fn written_outside(app: &mut RoutedApp, mut changes: Signal<u64>) -> String {
    app.dom.in_runtime(|| changes += 1);
    let _ = tokio::time::timeout(Duration::from_millis(20), app.dom.wait_for_work()).await;
    app.settle().await
}

#[tokio::test]
async fn a_newer_version_written_outside_is_shown() {
    let library = Arc::new(
        ScriptedLibraryRepository::default()
            .with_get_map(Ok(crypt(3, "#111111")))
            .with_get_map(Ok(crypt(4, "#222222")))
            .with_get_map(Ok(crypt(4, "#222222"))),
    );
    let (mut app, changes) = opened(library).await;
    let html = written_outside(&mut app, changes).await;
    assert!(html.contains("fill=\"#222222\""), "{html}");
}

#[tokio::test]
async fn a_write_that_left_this_map_alone_does_not_reload_it() {
    let library = Arc::new(
        ScriptedLibraryRepository::default()
            .with_get_map(Ok(crypt(3, "#111111")))
            .with_get_map(Ok(crypt(3, "#222222"))),
    );
    let (mut app, changes) = opened(library.clone()).await;
    let html = written_outside(&mut app, changes).await;
    assert!(html.contains("fill=\"#111111\""), "{html}");
    let read = LibraryCall::GetMap(MapId::new("m1"));
    assert_eq!(library.calls(), vec![read.clone(), read]);
}

#[tokio::test]
async fn a_map_trashed_outside_shows_not_found() {
    let library = Arc::new(
        ScriptedLibraryRepository::default()
            .with_get_map(Ok(crypt(3, "#111111")))
            .with_get_map(Err(LibraryFailure::NotFound))
            .with_get_map(Err(LibraryFailure::NotFound)),
    );
    let (mut app, changes) = opened(library).await;
    let html = written_outside(&mut app, changes).await;
    assert!(html.contains("Este mapa não está mais aqui"), "{html}");
}

#[test]
fn only_a_clean_autosave_behind_the_disk_reloads() {
    let clean = MapAutosave::new(3, 0);
    assert!(reloads(Some(4), &clean));
    assert!(reloads(None, &clean));
    assert!(!reloads(Some(3), &clean));
    let mut dirty = MapAutosave::new(3, 0);
    dirty.edited(1, Instant::now());
    assert!(!reloads(Some(4), &dirty));
    assert!(!reloads(None, &dirty));
}

#[test]
fn the_active_layer_survives_the_reload_while_it_exists() {
    let mut before = MapEditing::new(blank());
    let other = before
        .document()
        .layers()
        .iter()
        .map(daidalos_core::document::Layer::id)
        .find(|id| Some(*id) != before.active_layer())
        .expect("a new map has more than one layer");
    before.set_active_layer(other);
    let after = reopened(Some(&before), blank());
    assert_eq!(after.active_layer(), Some(other));
    assert_eq!(after.revision(), 0);
    assert!(!after.can_undo());

    before.set_active_layer(LayerId::FIRST);
    before
        .execute(EditCommand::SetLayerLocked {
            id: LayerId::FIRST,
            locked: true,
        })
        .expect("the first layer exists");
    assert!(!reopened(Some(&before), blank()).can_undo());
}

#[test]
fn a_new_document_waits_for_unsaved_changes_unless_saving_stopped() {
    let now = Instant::now();
    let mut autosave = MapAutosave::new(3, 0);
    assert!(!holds_unsaved(&autosave));
    autosave.edited(1, now);
    assert!(holds_unsaved(&autosave));
    autosave.retry_now(now);
    let job = autosave.due(now).expect("due at once");
    autosave.failed(job, &LibraryFailure::VersionConflict, now);
    assert!(!holds_unsaved(&autosave));
}
