//! Fechar a janela com o editor aberto: grava o pendente antes; se não grava,
//! a janela fica e o "Sair sem salvar?" aparece.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use daidalos_api::library::{MapId, UnixMillis};
use daidalos_api::maps::{MapPreview, MapSummary};
use daidalos_core::commands::EditCommand;
use daidalos_core::document::{DocumentName, LayerId, MapDocument};
use daidalos_core::library::MapName;
use dioxus::core::ScopeId;
use dioxus::prelude::*;

use super::super::EditorFrame;
use super::super::autosave::MapSaving;
use crate::editor::map_editing::MapEditing;
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{Listeners, mount, mouse, rerender};
use crate::services::{LibraryFailure, WindowChrome, WindowChromeHandle};
use crate::state::{MapAutosave, MapSaveDriver, MapSaveTarget};
use crate::test_support::{LibraryCall, ScriptedLibraryRepository};

/// A janela que só conta os pedidos de fechar.
#[derive(Default)]
struct CountingWindow {
    closes: RefCell<u32>,
}

impl WindowChrome for CountingWindow {
    fn minimize(&self) {}
    fn toggle_maximize(&self) {}
    fn is_maximized(&self) -> bool {
        false
    }
    fn close(&self) {
        *self.closes.borrow_mut() += 1;
    }
    fn start_drag(&self) {}
}

#[derive(Clone)]
struct Opened {
    repository: Arc<ScriptedLibraryRepository>,
    chrome: Rc<CountingWindow>,
    window: Rc<RefCell<Option<WindowChromeHandle>>>,
    edited: bool,
}

impl PartialEq for Opened {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.chrome, &other.chrome)
    }
}

fn crypt(edited: bool) -> MapEditing {
    let name = DocumentName::new("Cripta").expect("valid name");
    let mut editing = MapEditing::new(MapDocument::new(name));
    if edited {
        let lock = EditCommand::SetLayerLocked {
            id: LayerId::FIRST,
            locked: true,
        };
        editing.execute(lock).expect("the floor layer locks");
    }
    editing
}

#[component]
fn ClosingFrame(opened: Opened) -> Element {
    let chrome = opened.chrome.clone();
    let handle = use_context_provider(|| WindowChromeHandle::new(chrome, Signal::new(false)));
    opened.window.borrow_mut().replace(handle);
    let editing = use_signal(|| Some(crypt(opened.edited)));
    let autosave = use_signal(|| MapAutosave::new(3, 0));
    let map = use_signal(|| MapId::new("m1"));
    let repository = opened.repository.clone();
    let driver = use_hook(move || {
        let target = MapSaveTarget {
            map,
            editing,
            autosave,
        };
        MapSaveDriver::new(repository, target)
    });
    let saving = MapSaving {
        autosave,
        driver: Some(driver),
        on_reload: EventHandler::new(|()| {}),
        on_back: EventHandler::new(|()| {}),
    };
    rsx! { EditorFrame { path: Vec::new(), editing, overlay: None, saving: Some(saving) } }
}

struct Screen {
    dom: VirtualDom,
    opened: Opened,
}

impl Screen {
    fn open(repository: ScriptedLibraryRepository, edited: bool) -> Self {
        let opened = Opened {
            repository: Arc::new(repository),
            chrome: Rc::default(),
            window: Rc::default(),
            edited,
        };
        let props = ClosingFrameProps {
            opened: opened.clone(),
        };
        let mut dom = VirtualDom::new_with_props(ClosingFrame, props);
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        mount(&mut dom);
        Self { dom, opened }
    }

    /// O botão Fechar e o Alt+F4: `true` quando a janela tem de ficar.
    fn close_requested(&mut self) -> (bool, Listeners) {
        let window = self.opened.window.borrow().clone().expect("provided");
        let held = self
            .dom
            .in_scope(ScopeId::ROOT, move || window.close_requested());
        (held, rerender(&mut self.dom))
    }

    fn closes(&self) -> u32 {
        *self.opened.chrome.closes.borrow()
    }
}

fn saved() -> MapSummary {
    let name = MapName::new("Cripta").expect("valid name");
    let document = crypt(false);
    MapSummary {
        id: MapId::new("m1"),
        preview: MapPreview::of(document.document()),
        name,
        folder_id: None,
        doc_version: 4,
        created_at: UnixMillis::new(0),
        updated_at: UnixMillis::new(0),
        tags: Vec::new(),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn closing_with_a_pending_change_writes_it_and_lets_the_window_go() {
    let repository = ScriptedLibraryRepository::default().with_save_map_document(Ok(saved()));
    let mut screen = Screen::open(repository, true);
    let (held, _) = screen.close_requested();
    assert!(!held);
    assert_eq!(
        screen.opened.repository.calls(),
        vec![LibraryCall::SaveMapDocument(MapId::new("m1"), 3)]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn closing_a_saved_map_writes_nothing() {
    let mut screen = Screen::open(ScriptedLibraryRepository::default(), false);
    let (held, _) = screen.close_requested();
    assert!(!held);
    assert_eq!(screen.opened.repository.calls(), Vec::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_write_keeps_the_window_and_asks_before_closing() {
    let repository =
        ScriptedLibraryRepository::default().with_save_map_document(Err(LibraryFailure::Storage));
    let mut screen = Screen::open(repository, true);
    let (held, shown) = screen.close_requested();
    assert!(held);
    assert_eq!(screen.closes(), 0);
    let html = dioxus_ssr::render(&screen.dom);
    assert!(html.contains(">Sair sem salvar?</h2>"), "{html}");

    let leave = shown.with_attr(
        "class",
        "primary-button primary-button--inline primary-button--destructive",
    );
    mouse(&screen.dom, "click", leave);
    rerender(&mut screen.dom);
    assert_eq!(screen.closes(), 1);
}
