//! O grid na moldura: o botão do rodapé e o `#` mudam o documento por comando,
//! com a prévia do arraste só no viewport.

use std::cell::RefCell;
use std::rc::Rc;

use daidalos_core::document::{DocumentName, MapDocument};
use dioxus::core::ElementId;
use dioxus::html::{
    Modifiers, PlatformEventData, SerializedFormData, SerializedHtmlEventConverter,
};
use dioxus::prelude::*;
use tokio::time::Instant;

use super::super::EditorFrame;
use super::super::autosave::MapSaving;
use super::map_editing::press;
use crate::editor::map_editing::MapEditing;
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{Listeners, mount, mouse, rerender, type_text};
use crate::services::LibraryFailure;
use crate::state::MapAutosave;

/// Como a moldura abre.
#[derive(Clone, Copy, PartialEq)]
enum Opened {
    Map,
    /// O mapa com o salvamento parado por conflito.
    Stopped,
    Nothing,
}

/// O mapa em edição da moldura, para o teste ler documento e revisão.
#[derive(Clone, Default)]
struct EditingHandle(Rc<RefCell<Option<Signal<Option<MapEditing>>>>>);

impl PartialEq for EditingHandle {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

fn conflicted() -> MapAutosave {
    let now = Instant::now();
    let mut autosave = MapAutosave::new(3, 0);
    autosave.edited(1, now);
    autosave.retry_now(now);
    let job = autosave.due(now).expect("due at once");
    autosave.failed(job, &LibraryFailure::VersionConflict, now);
    autosave
}

#[component]
fn GridFrame(opened: Opened, handle: EditingHandle) -> Element {
    let editing = use_signal(move || {
        let name = DocumentName::new("Cripta").expect("valid name");
        (opened != Opened::Nothing).then(|| MapEditing::new(MapDocument::new(name)))
    });
    handle.0.replace(Some(editing));
    let autosave = use_signal(conflicted);
    let saving = (opened == Opened::Stopped).then(|| MapSaving {
        autosave,
        driver: None,
        on_reload: EventHandler::new(|()| {}),
        on_back: EventHandler::new(|()| {}),
    });
    rsx! { EditorFrame { path: Vec::new(), editing, overlay: None, saving } }
}

struct Screen {
    dom: VirtualDom,
    listeners: Listeners,
    handle: EditingHandle,
}

impl Screen {
    fn open(opened: Opened) -> Self {
        let handle = EditingHandle::default();
        let props = GridFrameProps {
            opened,
            handle: handle.clone(),
        };
        let mut dom = VirtualDom::new_with_props(GridFrame, props);
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        let listeners = mount(&mut dom);
        Self {
            dom,
            listeners,
            handle,
        }
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    fn key(&mut self, key: &str, modifiers: Modifiers) {
        let frame = self.listeners.of("keydown")[0];
        press(&mut self.dom, frame, key, modifiers);
    }

    fn document(&self) -> MapDocument {
        let editing = self.handle.0.borrow().expect("the frame rendered");
        self.dom.in_runtime(|| {
            let guard = editing.peek();
            guard.as_ref().expect("a map is open").document().clone()
        })
    }

    fn revision(&self) -> u64 {
        let editing = self.handle.0.borrow().expect("the frame rendered");
        self.dom.in_runtime(|| {
            let guard = editing.peek();
            guard.as_ref().expect("a map is open").revision()
        })
    }

    /// A tag `<path class="viewport-grid" …>`.
    fn grid_path(&self) -> String {
        let html = self.html();
        let start = html.find("class=\"viewport-grid\"").expect("grid path");
        let tag = &html[start..];
        tag[..tag.find('>').expect("tag closes")].to_owned()
    }

    fn undo_disabled(&self) -> bool {
        let html = self.html();
        html.split("<button")
            .find(|piece| piece.contains("Desfazer (Ctrl+Z)"))
            .expect("the undo button")
            .contains(" disabled")
    }

    /// Clica no botão "grid" e devolve os ouvintes do popover. O botão é
    /// achado pelo efeito: é o clique que abre o "Grid do mapa".
    fn open_popover(&mut self, opened: Opened) -> Listeners {
        let button = self
            .listeners
            .of("click")
            .into_iter()
            .find(|target| {
                let mut probe = Self::open(opened);
                mouse(&probe.dom, "click", *target);
                rerender(&mut probe.dom);
                probe.html().contains("aria-label=\"Grid do mapa\"")
            })
            .expect("a button opens the grid popover");
        mouse(&self.dom, "click", button);
        rerender(&mut self.dom)
    }

    fn slide(&mut self, target: ElementId, value: &str) {
        type_text(&self.dom, target, value);
        rerender(&mut self.dom);
    }

    fn release(&mut self, target: ElementId, value: &str) {
        dioxus::html::set_event_converter(Box::new(SerializedHtmlEventConverter));
        let data = SerializedFormData::new(value.to_owned(), Vec::new());
        let event = PlatformEventData::new(Box::new(data));
        self.dom
            .runtime()
            .handle_event("change", Event::new(Rc::new(event), true), target);
        rerender(&mut self.dom);
    }
}

#[test]
fn hash_hides_and_shows_the_grid_one_undo_step_each() {
    let mut screen = Screen::open(Opened::Map);
    let shown = screen.grid_path();
    assert!(!shown.contains("d=\"\""), "{shown}");

    screen.key("#", Modifiers::empty());
    let hidden = screen.grid_path();
    assert!(hidden.contains("d=\"\""), "{hidden}");
    assert!(screen.html().contains(">grid oculto</button>"));

    screen.key("#", Modifiers::empty());
    assert_eq!(screen.grid_path(), shown);
    assert!(screen.html().contains(">grid</button>"));

    screen.key("z", Modifiers::CONTROL);
    assert!(!screen.document().grid().visible);
    assert!(!screen.undo_disabled());
    screen.key("z", Modifiers::CONTROL);
    assert!(screen.document().grid().visible);
    assert!(screen.undo_disabled());
}

#[test]
fn hash_ignores_ctrl_alt_and_meta_but_takes_shift() {
    let mut screen = Screen::open(Opened::Map);
    for modifiers in [Modifiers::CONTROL, Modifiers::ALT, Modifiers::META] {
        screen.key("#", modifiers);
        assert!(screen.document().grid().visible, "{modifiers:?}");
        assert_eq!(screen.revision(), 0, "{modifiers:?}");
    }
    screen.key("#", Modifiers::SHIFT);
    assert!(!screen.document().grid().visible);
}

#[test]
fn a_popover_change_reaches_the_document_and_the_viewport_in_one_step() {
    let mut screen = Screen::open(Opened::Map);
    let popover = screen.open_popover(Opened::Map);
    let slider = popover.with_attr("aria-label", "Opacidade do grid");
    screen.slide(slider, "60");
    screen.slide(slider, "70");
    screen.release(slider, "70");

    assert!((screen.document().grid().opacity.get() - 0.7).abs() < 1e-6);
    let path = screen.grid_path();
    assert!(path.contains("stroke-opacity=\"0.7\""), "{path}");
    screen.key("z", Modifiers::CONTROL);
    assert!(screen.undo_disabled());
    let path = screen.grid_path();
    assert!(path.contains("stroke-opacity=\"0.25\""), "{path}");
}

#[test]
fn a_drag_previews_on_the_viewport_without_touching_the_document() {
    let mut screen = Screen::open(Opened::Map);
    let popover = screen.open_popover(Opened::Map);
    let saved = screen.document().grid();
    let slider = popover.with_attr("aria-label", "Opacidade do grid");
    screen.slide(slider, "80");

    let path = screen.grid_path();
    assert!(path.contains("stroke-opacity=\"0.8\""), "{path}");
    assert_eq!(screen.document().grid(), saved);
    assert_eq!(screen.revision(), 0);
    assert!(screen.undo_disabled());
}

#[test]
fn a_stopped_save_keeps_the_grid_and_disables_the_controls() {
    let mut screen = Screen::open(Opened::Stopped);
    screen.key("#", Modifiers::empty());
    assert!(screen.document().grid().visible);
    assert_eq!(screen.revision(), 0);

    screen.open_popover(Opened::Stopped);
    let html = screen.html();
    for control in [
        "Opacidade do grid",
        "Espessura do grid",
        "Cor do grid: #000000",
    ] {
        let tag = html
            .split('<')
            .find(|piece| piece.contains(control) && !piece.starts_with("div"))
            .expect("the control is rendered");
        assert!(tag.contains(" disabled"), "{control}: {tag}");
    }
}

#[test]
fn without_a_map_the_button_is_disabled_and_hash_does_nothing() {
    let mut screen = Screen::open(Opened::Nothing);
    let before = screen.html();
    let button = before
        .split("<button")
        .find(|piece| piece.contains(">grid</button>"))
        .expect("the grid button");
    assert!(button.contains(" disabled"), "{button}");

    screen.key("#", Modifiers::empty());
    assert_eq!(screen.html(), before);
}
