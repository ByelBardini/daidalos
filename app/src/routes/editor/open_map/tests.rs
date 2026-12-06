//! O editor roteado de verdade em `/maps/m1`: abrindo, o mapa com o fundo e o
//! grid do documento, não encontrado, sem rede e a sessão encerrada.

use std::sync::Arc;
use std::time::Duration;

use daidalos_api::library::MapId;
use daidalos_api::maps::{MapResponse, MapSummary};
use daidalos_core::document::{DocumentName, MapDocument};

use crate::routes::Route;
use crate::routes::library::fixtures::dom_events::{mount, mouse, rerender};
use crate::routes::library::fixtures::{map, ravenloft_view};
use crate::routes::routed_test_app::{RoutedApp, signed_in_as};
use crate::services::LibraryFailure;
use crate::state::{LibraryPlace, LibraryView, SessionPhase, SignedOutNotice};
use crate::test_support::{LibraryCall, ScriptedLibraryRepository};

const CRYPT: &str = "Cripta do Rei Afogado — térreo";

/// A cripta de Ravenloft com o id `m1`.
fn crypt() -> MapSummary {
    let mut crypt = map(CRYPT, Some("ravenloft"), 12);
    crypt.id = MapId::new("m1");
    crypt
}

/// A biblioteca de Ravenloft com a cripta como `m1`.
fn library_with_the_crypt() -> LibraryView {
    let mut view = ravenloft_view();
    view.maps[0] = crypt();
    view
}

/// O documento da cripta em pedra escura (`#4a5560`), lido como o server manda.
fn dark_stone_crypt() -> MapResponse {
    let document = MapDocument::new(DocumentName::new(CRYPT).expect("valid name"));
    let mut json = serde_json::to_value(&document).expect("the document serializes");
    json["background"] = serde_json::Value::from("#4a5560");
    MapResponse {
        summary: crypt(),
        document: serde_json::from_value(json).expect("a valid document"),
    }
}

/// O app em `/maps/m1` com a biblioteca de Ravenloft já lida.
fn editor_app(fake: ScriptedLibraryRepository) -> RoutedApp {
    let editor = Route::Editor {
        id: "m1".to_owned(),
    };
    let app = RoutedApp::at(editor, signed_in_as("mestre"), Arc::new(fake));
    app.hold_view(library_with_the_crypt());
    app
}

fn assert_ravenloft_path(html: &str) {
    let library = html
        .find("<a href=\"#\">Biblioteca</a>")
        .expect("library link");
    let folder = html
        .find("<a href=\"#\">Campanha de Ravenloft</a>")
        .expect("folder link");
    let map = html
        .find(&format!("<span class=\"title-bar__map\">{CRYPT}</span>"))
        .expect("map name");
    assert!(library < folder && folder < map, "{html}");
}

#[test]
fn while_the_map_is_read_the_frame_says_opening_with_the_path() {
    let mut app = editor_app(ScriptedLibraryRepository::default());
    let html = app.mount();
    assert!(
        html.contains("<p class=\"library-state__text\" role=\"status\">Abrindo o mapa…</p>"),
        "{html}"
    );
    assert!(!html.contains("viewport-canvas"), "{html}");
    assert_ravenloft_path(&html);
}

#[tokio::test]
async fn the_open_map_draws_its_background_and_grid() {
    let fake = ScriptedLibraryRepository::default().with_get_map(Ok(dark_stone_crypt()));
    let mut app = editor_app(fake);
    app.mount();
    let html = app.settle().await;
    assert!(html.contains("fill=\"#4a5560\""), "{html}");
    assert!(html.contains("class=\"viewport-grid\""), "{html}");
    assert!(!html.contains("Abrindo o mapa…"), "{html}");
    assert_ravenloft_path(&html);
}

#[tokio::test]
async fn the_map_is_read_by_its_id() {
    let fake = Arc::new(ScriptedLibraryRepository::default().with_get_map(Ok(dark_stone_crypt())));
    let editor = Route::Editor {
        id: "m1".to_owned(),
    };
    let mut app = RoutedApp::at(editor, signed_in_as("mestre"), Arc::clone(&fake));
    app.mount();
    app.settle().await;
    assert_eq!(fake.calls(), vec![LibraryCall::GetMap(MapId::new("m1"))]);
}

#[tokio::test]
async fn a_missing_map_says_so_and_goes_back_to_the_library_root() {
    let fake = ScriptedLibraryRepository::default().with_get_map(Err(LibraryFailure::NotFound));
    let mut app = editor_app(fake);
    mount(&mut app.dom);
    let _ = tokio::time::timeout(Duration::from_millis(20), app.dom.wait_for_work()).await;
    let shown = rerender(&mut app.dom);
    let html = dioxus_ssr::render(&app.dom);
    assert!(
        html.contains(">Este mapa não está mais aqui</h2>"),
        "{html}"
    );
    assert!(
        html.contains("Ele foi apagado ou movido para a lixeira."),
        "{html}"
    );
    assert!(html.contains(">Mapa não encontrado</span>"), "{html}");
    mouse(
        &app.dom,
        "click",
        shown.with_attr("class", "secondary-button"),
    );
    app.settle().await;
    assert_eq!(app.route(), "/");
    assert_eq!(app.place(), LibraryPlace::Folder(None));
}

#[tokio::test]
async fn an_unauthenticated_read_ends_the_session_and_lands_on_the_login() {
    let fake =
        ScriptedLibraryRepository::default().with_get_map(Err(LibraryFailure::Unauthenticated));
    let mut app = editor_app(fake);
    app.mount();
    app.settle().await;
    let ended = SessionPhase::SignedOut {
        notice: Some(SignedOutNotice::SessionEnded),
    };
    assert_eq!(app.session_phase(), ended);
    assert_eq!(app.route(), "/login");
}

#[tokio::test]
async fn offline_shows_the_error_and_retries_on_demand() {
    let fake = ScriptedLibraryRepository::default()
        .with_get_map(Err(LibraryFailure::Offline))
        .with_get_map(Ok(dark_stone_crypt()));
    let mut app = editor_app(fake);
    mount(&mut app.dom);
    let _ = tokio::time::timeout(Duration::from_millis(20), app.dom.wait_for_work()).await;
    let shown = rerender(&mut app.dom);
    let html = dioxus_ssr::render(&app.dom);
    assert!(
        html.contains("Sem conexão com o servidor. Confira sua internet e tente de novo."),
        "{html}"
    );
    mouse(
        &app.dom,
        "click",
        shown.with_attr("class", "secondary-button"),
    );
    let html = app.settle().await;
    assert!(html.contains("fill=\"#4a5560\""), "{html}");
}

#[tokio::test]
async fn the_open_map_starts_saved_and_sends_nothing() {
    let fake = Arc::new(ScriptedLibraryRepository::default().with_get_map(Ok(dark_stone_crypt())));
    let editor = Route::Editor {
        id: "m1".to_owned(),
    };
    let mut app = RoutedApp::at(editor, signed_in_as("mestre"), Arc::clone(&fake));
    app.mount();
    let html = app.settle().await;
    assert!(
        html.contains("<span class=\"title-bar__save\" role=\"status\">Salvo</span>"),
        "{html}"
    );
    assert!(!html.contains("editor-notice"), "{html}");
    assert_eq!(fake.calls(), vec![LibraryCall::GetMap(MapId::new("m1"))]);
}
