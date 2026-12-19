//! Sair do mapa e fechar a janela com texto digitado no cartão e ainda sem
//! sair do campo: o rascunho entra no documento antes do flush do autosave.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use daidalos_api::library::{MapId, UnixMillis};
use daidalos_api::maps::{MapPreview, MapSummary};
use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    Color, DocumentName, LayerId, MapDocument, Note, NoteIcon, NoteId, NoteText,
};
use daidalos_core::geometry::WorldPoint;
use daidalos_core::library::MapName;
use dioxus::core::ScopeId;
use dioxus::prelude::*;
use uuid::Uuid;

use super::super::EditorFrame;
use super::super::autosave::MapSaving;
use super::map_editing::settle;
use crate::editor::frame::TitleCrumb;
use crate::editor::map_editing::MapEditing;
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{Listeners, mount, mouse, rerender, type_text};
use crate::services::{WindowChrome, WindowChromeHandle};
use crate::state::{MapAutosave, MapSaveDriver, MapSaveTarget};
use crate::test_support::{LibraryCall, ScriptedLibraryRepository};

struct IdleWindow;

impl WindowChrome for IdleWindow {
    fn minimize(&self) {}
    fn toggle_maximize(&self) {}
    fn is_maximized(&self) -> bool {
        false
    }
    fn close(&self) {}
    fn start_drag(&self) {}
}

/// O que o teste enxerga de dentro da moldura.
#[derive(Default)]
struct Seen {
    window: Option<WindowChromeHandle>,
    editing: Option<Signal<Option<MapEditing>>>,
    autosave: Option<Signal<MapAutosave>>,
    left: bool,
}

#[derive(Clone)]
struct Opened {
    /// Com janela, a barra tem o Fechar; sem ela, só o caminho sai do mapa.
    windowed: bool,
    repository: Arc<ScriptedLibraryRepository>,
    seen: Rc<RefCell<Seen>>,
}

impl PartialEq for Opened {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.seen, &other.seen)
    }
}

/// Um mapa já salvo, com uma nota sem texto selecionada: o cartão aberto.
fn crypt() -> MapEditing {
    let name = DocumentName::new("Cripta").expect("valid name");
    let note = Note {
        id: NoteId::from_uuid(Uuid::from_u128(1)),
        position: WorldPoint::new(2.0, 2.0).expect("finite"),
        text: NoteText::default(),
        icon: NoteIcon::Note,
        color: Color::rgb(0xd8, 0xb2, 0x5a),
    };
    let mut document = MapDocument::new(name);
    let add = EditCommand::AddNotes {
        layer: LayerId::FIFTH,
        notes: vec![note.clone()],
    };
    add.apply(&mut document).expect("the notes layer takes it");
    let mut editing = MapEditing::new(document);
    editing.set_active_layer(LayerId::FIFTH);
    editing.select_note(note.id);
    editing
}

#[component]
fn LeavingFrame(opened: Opened) -> Element {
    let windowed = opened.windowed;
    let handle = use_hook(move || {
        let handle = WindowChromeHandle::new(Rc::new(IdleWindow), Signal::new(false));
        windowed.then(|| provide_context(handle))
    });
    let editing = use_signal(|| Some(crypt()));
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
        on_reload: use_callback(|()| {}),
        on_back: use_callback(|()| {}),
    };
    let seen = opened.seen.clone();
    let on_leave = use_callback(move |()| seen.borrow_mut().left = true);
    let library = TitleCrumb {
        label: "Biblioteca".to_owned(),
        on_select: Some(on_leave),
    };
    let map_crumb = TitleCrumb {
        label: "Cripta".to_owned(),
        on_select: None,
    };
    let path = vec![library, map_crumb];
    {
        let mut seen = opened.seen.borrow_mut();
        seen.window = handle;
        seen.editing = Some(editing);
        seen.autosave = Some(autosave);
    }
    rsx! { EditorFrame { path, editing, overlay: None, saving } }
}

struct Screen {
    dom: VirtualDom,
    opened: Opened,
    listeners: Listeners,
}

impl Screen {
    fn with_draft(text: &str) -> Self {
        Self::open(text, false)
    }

    fn open(text: &str, windowed: bool) -> Self {
        let repository = ScriptedLibraryRepository::default().with_save_map_document(Ok(saved()));
        let opened = Opened {
            windowed,
            repository: Arc::new(repository),
            seen: Rc::default(),
        };
        let props = LeavingFrameProps {
            opened: opened.clone(),
        };
        let mut dom = VirtualDom::new_with_props(LeavingFrame, props);
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        let listeners = mount(&mut dom);
        let field = listeners.with_attr("aria-label", "Texto da nota");
        type_text(&dom, field, text);
        rerender(&mut dom);
        Self {
            dom,
            opened,
            listeners,
        }
    }

    /// O texto da nota e se o autosave gravou a revisão em que ele está.
    fn saved_text(&self) -> (String, bool) {
        let seen = self.opened.seen.borrow();
        let (editing, autosave) = (seen.editing, seen.autosave);
        drop(seen);
        self.dom.in_scope(ScopeId::ROOT, || {
            let editing = editing.expect("rendered");
            let guard = editing.peek();
            let state = guard.as_ref().expect("a map is open");
            let text = state.active_notes()[0].text.as_str().to_owned();
            let autosave = autosave.expect("rendered");
            let autosave = autosave.peek();
            let saved = autosave.is_clean() && autosave.latest_revision() == state.revision();
            (text, saved)
        })
    }

    fn close_requested(&mut self) -> (bool, String) {
        let window = self.opened.seen.borrow().window.clone();
        let window = window.expect("the frame rendered");
        let held = self
            .dom
            .in_scope(ScopeId::ROOT, move || window.close_requested());
        rerender(&mut self.dom);
        (held, dioxus_ssr::render(&self.dom))
    }
}

fn saved() -> MapSummary {
    MapSummary {
        id: MapId::new("m1"),
        name: MapName::new("Cripta").expect("valid name"),
        folder_id: None,
        preview: MapPreview::of(&MapDocument::new(
            DocumentName::new("Cripta").expect("valid name"),
        )),
        doc_version: 4,
        created_at: UnixMillis::new(0),
        updated_at: UnixMillis::new(0),
        tags: Vec::new(),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn closing_the_window_with_a_draft_writes_the_text_first() {
    let mut screen = Screen::open("Cofre do rei", true);
    let (held, _) = screen.close_requested();
    assert!(!held);
    assert_eq!(
        screen.opened.repository.calls(),
        vec![LibraryCall::SaveMapDocument(MapId::new("m1"), 3)]
    );
    assert_eq!(screen.saved_text(), ("Cofre do rei".to_owned(), true));
}

#[tokio::test(flavor = "multi_thread")]
async fn closing_with_a_draft_over_the_limit_keeps_the_window_and_asks() {
    let mut screen = Screen::open(&"a".repeat(2134), true);
    let (held, html) = screen.close_requested();
    assert!(held);
    assert!(html.contains(">Sair sem salvar?</h2>"), "{html}");
    assert_eq!(screen.opened.repository.calls(), Vec::new());
}

fn asks(screen: &Screen) -> bool {
    dioxus_ssr::render(&screen.dom).contains(">Sair sem salvar?</h2>")
}

/// Uma moldura com `text` no cartão, depois do clique em "Biblioteca". O link
/// não tem atributo dinâmico: é o `click` que pergunta, na hora, numa moldura
/// igual com um texto que não cabe.
fn after_the_library_click(text: &str) -> Screen {
    let too_long = "a".repeat(2134);
    let count = Screen::with_draft(&too_long).listeners.of("click").len();
    let index = (0..count)
        .find(|index| {
            let mut probe = Screen::with_draft(&too_long);
            mouse(&probe.dom, "click", probe.listeners.of("click")[*index]);
            rerender(&mut probe.dom);
            asks(&probe)
        })
        .expect("the library link asks before leaving");
    let mut screen = Screen::with_draft(text);
    mouse(&screen.dom, "click", screen.listeners.of("click")[index]);
    rerender(&mut screen.dom);
    screen
}

#[tokio::test(flavor = "multi_thread")]
async fn leaving_the_map_with_a_draft_saves_the_text_before_going() {
    let mut screen = after_the_library_click("Cofre do rei");
    // A saída espera o flush, que responde de outra tarefa.
    for _ in 0..20 {
        if screen.opened.seen.borrow().left {
            break;
        }
        settle(&mut screen.dom).await;
    }
    assert!(screen.opened.seen.borrow().left);
    assert_eq!(screen.saved_text(), ("Cofre do rei".to_owned(), true));
}

#[tokio::test(flavor = "multi_thread")]
async fn leaving_the_map_with_a_draft_over_the_limit_asks_first() {
    let screen = after_the_library_click(&"a".repeat(2134));
    assert!(asks(&screen));
    assert!(!screen.opened.seen.borrow().left);
    assert_eq!(screen.opened.repository.calls(), Vec::new());
}
