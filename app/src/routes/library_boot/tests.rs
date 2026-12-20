use std::rc::Rc;
use std::time::Duration;

use daidalos_api::folders::FolderListResponse;
use daidalos_api::library::MapId;
use daidalos_api::library::UnixMillis;
use daidalos_api::maps::{MapListResponse, MapSummary};
use daidalos_api::tags::TagListResponse;
use dioxus::core::NoOpMutations;
use dioxus::history::{History, MemoryHistory};

use super::*;
use crate::i18n::Translator;
use crate::routes::Route;
use crate::routes::library::fixtures::dom_events::{mount, mouse, rerender};
use crate::routes::library::fixtures::map;
use crate::services::WindowChrome;
use crate::services::{InMemoryObjectStore, InMemoryTextureStore, InMemoryThumbnailStore};
use crate::test_support::{
    FixedWallClock, LibraryCall, ScriptedLibraryOpener, ScriptedLibraryRepository,
};

struct StillWindow;

impl WindowChrome for StillWindow {
    fn minimize(&self) {}
    fn toggle_maximize(&self) {}
    fn is_maximized(&self) -> bool {
        false
    }
    fn close(&self) {}
    fn start_drag(&self) {}
}

fn empty_library() -> Arc<dyn LibraryRepository> {
    Arc::new(library_of(Vec::new()))
}

fn library_of(maps: Vec<MapSummary>) -> ScriptedLibraryRepository {
    ScriptedLibraryRepository::default()
        .with_list_folders(Ok(FolderListResponse {
            folders: Vec::new(),
            root_map_count: 1,
        }))
        .with_list_tags(Ok(TagListResponse { tags: Vec::new() }))
        .with_list_maps(Ok(MapListResponse { maps }))
}

#[component]
fn BootedApp() -> Element {
    use_context_provider(|| WindowChromeHandle::new(Rc::new(StillWindow), Signal::new(false)));
    rsx! { LibraryBoot { Router::<Route> {} } }
}

fn booted(opener: ScriptedLibraryOpener) -> VirtualDom {
    booted_with(opener, Arc::new(InMemoryThumbnailStore::default()))
}

fn booted_with(opener: ScriptedLibraryOpener, thumbnails: Arc<dyn ThumbnailStore>) -> VirtualDom {
    let dom = VirtualDom::new(BootedApp);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    let history: Rc<dyn History> = Rc::new(MemoryHistory::with_initial_path(Route::Library {}));
    dom.provide_root_context(history);
    dom.provide_root_context(LibraryPorts {
        opener: Arc::new(opener),
        clock: Arc::new(FixedWallClock::at(UnixMillis::new(0))),
    });
    let textures: Arc<dyn TextureStore> = Arc::new(InMemoryTextureStore::default());
    let objects: Arc<dyn ObjectStore> = Arc::new(InMemoryObjectStore::default());
    dom.provide_root_context(textures);
    dom.provide_root_context(objects);
    dom.provide_root_context(thumbnails);
    dom
}

async fn settle(dom: &mut VirtualDom) -> String {
    for _ in 0..6 {
        let _ = tokio::time::timeout(Duration::from_millis(20), dom.wait_for_work()).await;
        dom.render_immediate(&mut NoOpMutations);
    }
    dioxus_ssr::render(dom)
}

#[tokio::test]
async fn while_the_library_opens_the_window_can_still_be_closed() {
    let mut dom = booted(ScriptedLibraryOpener::default().opening(empty_library()));
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    assert!(
        html.contains("role=\"status\">Abrindo a biblioteca…</p>"),
        "{html}"
    );
    assert!(html.contains("aria-label=\"Fechar\""), "{html}");
    assert!(!html.contains("library-frame"), "{html}");
}

#[tokio::test]
async fn an_opened_library_shows_the_first_screen_without_any_login() {
    let mut dom = booted(ScriptedLibraryOpener::default().opening(empty_library()));
    dom.rebuild_in_place();
    let html = settle(&mut dom).await;
    assert!(html.contains("class=\"library-frame\""), "{html}");
    assert!(html.contains("Nenhum mapa ainda"), "{html}");
    assert!(!html.contains("title-bar__account"), "{html}");
    assert!(!html.contains("Sair") && !html.contains("Senha"), "{html}");
}

#[tokio::test]
async fn a_library_that_does_not_open_says_so_and_offers_to_retry() {
    let mut dom = booted(ScriptedLibraryOpener::default().failing());
    dom.rebuild_in_place();
    let html = settle(&mut dom).await;
    assert!(
        html.contains("Não deu para abrir sua biblioteca neste computador."),
        "{html}"
    );
    assert!(html.contains(">Tentar de novo<"), "{html}");
    assert!(html.contains("aria-label=\"Fechar\""), "{html}");
}

#[tokio::test]
async fn retrying_opens_the_library_the_second_time() {
    let opener = ScriptedLibraryOpener::default()
        .failing()
        .opening(empty_library());
    let mut dom = booted(opener);
    mount(&mut dom);
    let _ = tokio::time::timeout(Duration::from_millis(20), dom.wait_for_work()).await;
    let failed = rerender(&mut dom);
    let retry = failed.of("click").first().copied();
    mouse(
        &dom,
        "click",
        retry.expect("the failure screen has a retry button"),
    );
    let html = settle(&mut dom).await;
    assert!(html.contains("class=\"library-frame\""), "{html}");
}

#[tokio::test]
async fn an_opened_library_shows_the_cached_thumbnail_on_the_card() {
    let store = Arc::new(InMemoryThumbnailStore::default());
    store
        .save(&MapId::new("Cripta"), 1, b"um")
        .expect("a valid id");
    let library = Arc::new(library_of(vec![map("Cripta", None, 0)]));
    let mut dom = booted_with(ScriptedLibraryOpener::default().opening(library), store);
    dom.rebuild_in_place();
    let html = settle(&mut dom).await;
    assert!(html.contains("data:image/png;base64,dW0="), "{html}");
}

#[tokio::test]
async fn an_opened_library_reads_the_map_that_still_has_no_thumbnail_to_draw_it() {
    let library = Arc::new(library_of(vec![map("Cripta", None, 0)]));
    let opener = ScriptedLibraryOpener::default().opening(library.clone());
    let mut dom = booted(opener);
    dom.rebuild_in_place();
    let _ = settle(&mut dom).await;
    let read = LibraryCall::GetMap(MapId::new("Cripta"));
    assert!(library.calls().contains(&read), "{:?}", library.calls());
}

#[tokio::test(start_paused = true)]
async fn a_write_from_outside_reads_the_library_again() {
    let library = Arc::new(library_of(Vec::new()));
    let opener = ScriptedLibraryOpener::default().opening(library.clone());
    let mut dom = booted(opener);
    dom.rebuild_in_place();
    let _ = settle(&mut dom).await;
    library.set_change_stamp(1);
    for _ in 0..3 {
        let _ = tokio::time::timeout(Duration::from_millis(1200), dom.wait_for_work()).await;
        dom.render_immediate(&mut NoOpMutations);
    }
    let listed = library
        .calls()
        .iter()
        .filter(|call| matches!(call, LibraryCall::ListFolders))
        .count();
    assert_eq!(listed, 2, "{:?}", library.calls());
}
