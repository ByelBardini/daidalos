//! As miniaturas na tela: a grade, a lixeira e a rota com (e sem) o
//! `ThumbnailDriver` no contexto.

use std::sync::Arc;

use daidalos_api::folders::FolderListResponse;
use daidalos_api::library::{MapId, UnixMillis};
use daidalos_api::maps::{MapListResponse, MapPreview, MapSummary};
use daidalos_api::tags::TagListResponse;
use daidalos_api::trash::{TrashItem, TrashKind};
use daidalos_core::document::{DocumentName, MapDocument};
use dioxus::core::ScopeId;
use dioxus::prelude::*;

use crate::routes::Route;
use crate::routes::library::fixtures::{EventLog, map, ravenloft_view, screen_dom};
use crate::routes::routed_test_app::RoutedApp;
use crate::services::{
    InMemoryObjectStore, InMemoryTextureStore, InMemoryThumbnailStore, LibraryRepository,
    ThumbnailStore,
};
use crate::state::{
    LibraryPlace, LibraryView, LoadState, ThreadExecutor, ThumbnailDriver, ThumbnailPorts,
    Thumbnails,
};
use crate::test_support::ScriptedLibraryRepository;

/// `data:` de `b"um"` e de `b"tres"`.
const FIRST: &str = "data:image/png;base64,dW0=";
const THIRD: &str = "data:image/png;base64,dHJlcw==";

/// O cache com a miniatura de `m1` e a de `m3`; `m2` não tem.
fn cache() -> Arc<InMemoryThumbnailStore> {
    let store = Arc::new(InMemoryThumbnailStore::default());
    for (id, png) in [("m1", &b"um"[..]), ("m3", &b"tres"[..])] {
        store.save(&MapId::new(id), 1, png).expect("a valid id");
    }
    store
}

fn summary(id: &str) -> MapSummary {
    let mut summary = map(id, None, 0);
    summary.doc_version = 1;
    summary
}

/// Põe no `dom` o que a ligação do app põe: o estado e o driver.
fn provide_thumbnails(dom: &VirtualDom) -> ThumbnailDriver {
    let signal = dom.in_scope(ScopeId::ROOT, || Signal::new(Thumbnails::default()));
    let repository: Arc<dyn LibraryRepository> = Arc::new(ScriptedLibraryRepository::default());
    let ports = ThumbnailPorts {
        repository,
        store: cache(),
        textures: Arc::new(InMemoryTextureStore::default()),
        objects: Arc::new(InMemoryObjectStore::default()),
        executor: Arc::new(ThreadExecutor),
    };
    let driver = ThumbnailDriver::new(ports, signal);
    dom.provide_root_context(signal);
    dom.provide_root_context(driver.clone());
    driver
}

fn root_view() -> LibraryView {
    LibraryView {
        place: LibraryPlace::Folder(None),
        folders: FolderListResponse {
            folders: Vec::new(),
            root_map_count: 3,
        },
        maps: ["m1", "m2", "m3"].map(summary).to_vec(),
        ..ravenloft_view()
    }
}

fn trash_view() -> LibraryView {
    let item = |id: &str| TrashItem {
        kind: TrashKind::Map,
        id: id.to_owned(),
        name: id.to_owned(),
        origin: None,
        deleted_at: UnixMillis::new(0),
        purge_at: UnixMillis::new(1),
        preview: Some(MapPreview::of(&MapDocument::new(
            DocumentName::new(id).expect("a valid name"),
        ))),
        contents: None,
    };
    LibraryView {
        place: LibraryPlace::Trash,
        load: LoadState::Ready,
        trash: vec![item("m1"), item("m2")],
        ..LibraryView::default()
    }
}

/// O pedaço do HTML entre o `marker` e o fim do item de lista.
fn item_with<'a>(html: &'a str, marker: &str) -> &'a str {
    let start = html.find(marker).expect("the item is shown");
    let rest = &html[start..];
    &rest[..rest.find("</li>").expect("the item closes")]
}

#[test]
fn each_grid_tile_shows_the_picture_of_its_own_map() {
    let mut dom = screen_dom(root_view(), &EventLog::default());
    let driver = provide_thumbnails(&dom);
    dom.in_scope(ScopeId::ROOT, || driver.request(&root_view().maps));
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    let first = item_with(&html, "id=\"library-map-m1\"");
    assert!(first.contains(FIRST), "{first}");
    let second = item_with(&html, "id=\"library-map-m2\"");
    assert!(!second.contains("<img"), "{second}");
    assert!(second.contains("<pattern"), "{second}");
    let third = item_with(&html, "id=\"library-map-m3\"");
    assert!(third.contains(THIRD), "{third}");
}

#[test]
fn without_the_driver_the_grid_draws_the_background_and_grid() {
    let mut dom = screen_dom(root_view(), &EventLog::default());
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    assert!(!html.contains("<img class=\"map-tile__thumb"), "{html}");
    assert_eq!(html.matches("<pattern").count(), 3, "{html}");
}

#[test]
fn the_trash_shows_the_last_stored_picture_filling_its_box() {
    let mut dom = screen_dom(trash_view(), &EventLog::default());
    provide_thumbnails(&dom);
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    let first = item_with(&html, "class=\"trash-row\"");
    assert!(first.contains(FIRST), "{first}");
    assert!(first.contains("width: 100%; height: 100%"), "{first}");
    assert_eq!(
        html.matches("<img class=\"map-tile__thumb").count(),
        1,
        "{html}"
    );
    assert_eq!(html.matches("<pattern").count(), 1, "{html}");
}

#[tokio::test]
async fn the_route_asks_for_the_pictures_of_the_maps_it_reads() {
    let view = root_view();
    let fake = ScriptedLibraryRepository::default()
        .with_list_folders(Ok(view.folders.clone()))
        .with_list_tags(Ok(TagListResponse { tags: Vec::new() }))
        .with_list_maps(Ok(MapListResponse { maps: view.maps }));
    let mut app = RoutedApp::at(Route::Library {}, Arc::new(fake));
    provide_thumbnails(&app.dom);
    app.mount();
    let html = app.settle().await;
    let first = item_with(&html, "id=\"library-map-m1\"");
    assert!(first.contains(FIRST), "{first}");
    let third = item_with(&html, "id=\"library-map-m3\"");
    assert!(third.contains(THIRD), "{third}");
}
