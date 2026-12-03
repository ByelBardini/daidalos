//! A biblioteca roteada de verdade: a chegada lê a raiz, o mapa criado abre o
//! editor e o "Sair" vai pela sessão.

use std::sync::Arc;

use daidalos_api::folders::FolderListResponse;
use daidalos_api::library::{FolderId, MapId};
use daidalos_api::maps::{MapListQuery, MapListResponse, MapScope, MapSummary};
use daidalos_api::tags::TagListResponse;
use daidalos_core::library::MapName;

use crate::routes::Route;
use crate::routes::library::fixtures::dom_events::{mount, rerender, submit};
use crate::routes::library::fixtures::{map, ravenloft_view};
use crate::routes::routed_test_app::{RoutedApp, signed_in_as};
use crate::services::LibraryFailure;
use crate::state::{LibraryPlace, LibraryView};
use crate::test_support::{LibraryCall, ScriptedLibraryRepository};

/// O fake responde uma leitura inteira do lugar com o painel e os mapas de
/// `view`.
fn answering_one_read(
    fake: ScriptedLibraryRepository,
    view: &LibraryView,
) -> ScriptedLibraryRepository {
    fake.with_list_folders(Ok(view.folders.clone()))
        .with_list_tags(Ok(TagListResponse {
            tags: view.tags.clone(),
        }))
        .with_list_maps(Ok(MapListResponse {
            maps: view.maps.clone(),
        }))
}

fn root_maps() -> LibraryView {
    LibraryView {
        folders: FolderListResponse {
            folders: Vec::new(),
            root_map_count: 2,
        },
        maps: vec![
            map("Taverna Sangue de Vinha", None, 30),
            map("Estrada para Vallaki", None, 90),
        ],
        ..ravenloft_view()
    }
}

#[tokio::test]
async fn arriving_signed_in_reads_the_root_and_shows_its_maps() {
    let fake = Arc::new(answering_one_read(
        ScriptedLibraryRepository::default(),
        &root_maps(),
    ));
    let mut app = RoutedApp::at(Route::Library {}, signed_in_as("mestre"), Arc::clone(&fake));
    let first = app.mount();
    assert!(first.contains("Abrindo a biblioteca…"), "{first}");
    let html = app.settle().await;
    for name in ["Taverna Sangue de Vinha", "Estrada para Vallaki"] {
        assert!(html.contains(&format!(">{name}</span>")), "{name}: {html}");
    }
    let calls = fake.calls();
    assert!(
        matches!(
            calls.as_slice(),
            [
                LibraryCall::ListFolders,
                LibraryCall::ListTags,
                LibraryCall::ListMaps(MapListQuery {
                    scope: MapScope::Folder(None),
                    ..
                })
            ]
        ),
        "{calls:?}"
    );
}

#[tokio::test]
async fn arriving_reopens_the_place_the_view_already_holds() {
    let fake = Arc::new(answering_one_read(
        ScriptedLibraryRepository::default(),
        &ravenloft_view(),
    ));
    let mut app = RoutedApp::at(Route::Library {}, signed_in_as("mestre"), Arc::clone(&fake));
    app.hold_view(ravenloft_view());
    app.mount();
    app.settle().await;
    let ravenloft = Some(FolderId::new("ravenloft"));
    assert!(
        fake.calls().iter().any(|call| matches!(call, LibraryCall::ListMaps(query) if query.scope == MapScope::Folder(ravenloft.clone()))),
        "{:?}",
        fake.calls()
    );
    assert_eq!(app.place(), LibraryPlace::Folder(ravenloft));
}

/// A biblioteca vazia pronta, com o "Novo mapa" do estado vazio aberto e o
/// formulário enviado; o fake cria `created`.
async fn create_map_from_the_empty_library(
    created: Result<MapSummary, LibraryFailure>,
) -> RoutedApp {
    let empty = LibraryView {
        folders: FolderListResponse {
            folders: Vec::new(),
            root_map_count: 0,
        },
        tags: Vec::new(),
        maps: Vec::new(),
        ..LibraryView::default()
    };
    let fake =
        answering_one_read(ScriptedLibraryRepository::default(), &empty).with_create_map(created);
    let mut app = RoutedApp::at(Route::Library {}, signed_in_as("mestre"), Arc::new(fake));
    mount(&mut app.dom);
    let _ = tokio::time::timeout(
        std::time::Duration::from_millis(20),
        app.dom.wait_for_work(),
    )
    .await;
    let ready = rerender(&mut app.dom);
    let new_map = ready.with_attr("class", "primary-button primary-button--inline");
    crate::routes::library::fixtures::dom_events::mouse(&app.dom, "click", new_map);
    let dialog = rerender(&mut app.dom);
    submit(&app.dom, dialog.of("submit")[0]);
    app
}

#[tokio::test]
async fn a_created_map_opens_its_editor() {
    let mut created = map("Novo mapa", None, 0);
    created.id = MapId::new("m1");
    let mut app = create_map_from_the_empty_library(Ok(created)).await;
    app.settle().await;
    assert_eq!(app.route(), "/maps/m1");
}

#[tokio::test]
async fn a_map_that_fails_to_be_created_stays_in_the_library() {
    let mut app = create_map_from_the_empty_library(Err(LibraryFailure::Offline)).await;
    let html = app.settle().await;
    assert_eq!(app.route(), "/");
    assert!(!html.contains("Criar e abrir"), "the dialog closes: {html}");
    let name = MapName::new("Novo mapa").expect("valid");
    assert!(
        !html.contains(&format!("value=\"{}\"", name.as_str())),
        "{html}"
    );
}
