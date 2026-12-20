//! Exportar pelo editor: o botão, o Ctrl+E, o diálogo, o pedido ao driver e a
//! faixa.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

use daidalos_core::document::{DocumentName, MapDocument};
use daidalos_core::export::ImageFormat;
use dioxus::core::ElementId;
use dioxus::html::Modifiers;
use dioxus::prelude::*;

use crate::editor::export_options::ExportMemory;
use crate::editor::export_options::fixtures::{add_notes, check_box, room_map};
use crate::i18n::Translator;
use crate::routes::EditorScreen;
use crate::routes::library::fixtures::dom_events::{Listeners, mount, mouse, press_with, rerender};
use crate::services::{
    InMemoryExportSink, InMemoryObjectStore, InMemoryTextureStore, SaveKind, ScriptedSavePicker,
};
use crate::state::{ExportDriver, ExportExecutor, ExportPorts, ExportStatus};

const BUTTON: &str = "Exportar (Ctrl+E)";
const CONFIRM: &str = "primary-button primary-button--inline";

/// Guarda os trabalhos sem rodar: a exportação fica em andamento.
#[derive(Default)]
struct HeldJobs(Mutex<Vec<Box<dyn FnOnce() + Send>>>);

impl ExportExecutor for HeldJobs {
    fn run(&self, job: Box<dyn FnOnce() + Send>) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(job);
    }
}

#[derive(Clone)]
struct Fakes {
    picker: Arc<ScriptedSavePicker>,
    status: Rc<Cell<Option<Signal<ExportStatus>>>>,
}

impl PartialEq for Fakes {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.status, &other.status)
    }
}

#[component]
fn HostedEditor(fakes: Fakes, document: Option<MapDocument>) -> Element {
    let status = use_context_provider(|| Signal::new(ExportStatus::default()));
    let memory = use_context_provider(|| Signal::new(ExportMemory::default()));
    fakes.status.set(Some(status));
    let picker = fakes.picker.clone();
    use_context_provider(move || {
        let ports = ExportPorts {
            picker,
            sink: Arc::new(InMemoryExportSink::default()),
            textures: Arc::new(InMemoryTextureStore::default()),
            objects: Arc::new(InMemoryObjectStore::default()),
            executor: Arc::new(HeldJobs::default()),
        };
        ExportDriver::new(ports, status, memory)
    });
    rsx! { EditorScreen { document } }
}

struct Hosted {
    dom: VirtualDom,
    fakes: Fakes,
    listeners: Listeners,
}

fn hosted(with_map: bool) -> Hosted {
    hosted_on(with_map.then(|| room_map(10, 6)))
}

/// A sala com uma nota, no mapa chamado como o das telas.
fn noted_room() -> MapDocument {
    let mut map = room_map(10, 6);
    let name = DocumentName::new("Cripta do Rei Afogado").expect("a valid name");
    map.rename(name);
    add_notes(&mut map, &["Armadilha"]);
    map
}

fn hosted_on(document: Option<MapDocument>) -> Hosted {
    let answers = vec![Some("saida/Cripta.png".into())];
    let fakes = Fakes {
        picker: Arc::new(ScriptedSavePicker::new(answers)),
        status: Rc::default(),
    };
    let props = HostedEditorProps {
        fakes: fakes.clone(),
        document,
    };
    let mut dom = VirtualDom::new_with_props(HostedEditor, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    let listeners = mount(&mut dom);
    Hosted {
        dom,
        fakes,
        listeners,
    }
}

impl Hosted {
    fn frame(&self) -> ElementId {
        self.listeners.of("keydown")[0]
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    fn press(&mut self, key: Key, modifiers: Modifiers) -> Listeners {
        press_with(&self.dom, self.frame(), key, modifiers);
        rerender(&mut self.dom)
    }

    fn ctrl_e(&mut self) -> Listeners {
        self.press(Key::Character("e".to_owned()), Modifiers::CONTROL)
    }

    fn status(&self) -> ExportStatus {
        let signal = self.fakes.status.get().expect("the host mounted");
        self.dom.in_runtime(|| signal.peek().clone())
    }
}

fn dialog_open(html: &str) -> bool {
    html.contains("id=\"export-title\"")
}

fn export_button(html: &str) -> &str {
    html.split("<button")
        .find(|piece| piece.contains(BUTTON))
        .expect("the title bar has the export button")
}

#[test]
fn the_button_waits_for_the_map_to_open() {
    let closed = hosted(false).html();
    assert!(export_button(&closed).contains(" disabled"), "{closed}");
    let open = hosted(true).html();
    assert!(!export_button(&open).contains(" disabled"), "{open}");
    assert!(!dialog_open(&open), "{open}");
}

#[test]
fn the_button_opens_the_dialog() {
    let mut editor = hosted(true);
    let button = editor.listeners.with_attr("aria-label", BUTTON);
    mouse(&editor.dom, "click", button);
    rerender(&mut editor.dom);
    assert!(dialog_open(&editor.html()), "{}", editor.html());
}

#[test]
fn ctrl_e_opens_the_dialog_and_escape_closes_it() {
    let mut editor = hosted(true);
    let dialog = editor.ctrl_e();
    assert!(dialog_open(&editor.html()), "{}", editor.html());
    press_with(
        &editor.dom,
        dialog.of("keydown")[0],
        Key::Escape,
        Modifiers::empty(),
    );
    rerender(&mut editor.dom);
    assert!(!dialog_open(&editor.html()), "{}", editor.html());
    assert_eq!(editor.status(), ExportStatus::Idle);
}

#[test]
fn ctrl_e_without_a_map_opens_nothing() {
    let mut editor = hosted(false);
    editor.ctrl_e();
    assert!(!dialog_open(&editor.html()), "{}", editor.html());
}

#[test]
fn plain_e_and_ctrl_shift_e_do_not_open_the_dialog() {
    let mut editor = hosted(true);
    editor.press(Key::Character("e".to_owned()), Modifiers::empty());
    let both = Modifiers::CONTROL | Modifiers::SHIFT;
    editor.press(Key::Character("E".to_owned()), both);
    assert!(!dialog_open(&editor.html()), "{}", editor.html());
}

#[test]
fn tool_keys_do_nothing_while_the_dialog_is_open() {
    let mut editor = hosted(true);
    editor.ctrl_e();
    editor.press(Key::Character("r".to_owned()), Modifiers::empty());
    let html = editor.html();
    assert!(
        html.contains("aria-label=\"Selecionar (V)\" aria-pressed=\"true\""),
        "{html}"
    );
    assert!(dialog_open(&html), "{html}");
}

#[test]
fn confirming_asks_where_to_save_closes_and_shows_the_strip() {
    let mut editor = hosted(true);
    let dialog = editor.ctrl_e();
    mouse(&editor.dom, "click", dialog.with_attr("class", CONFIRM));
    rerender(&mut editor.dom);
    let asked = editor.fakes.picker.asked();
    assert_eq!(
        asked,
        [("Cripta".to_owned(), SaveKind::Image(ImageFormat::Png))]
    );
    let running = ExportStatus::Running {
        file_name: "Cripta.png".to_owned(),
        percent: 0,
    };
    assert_eq!(editor.status(), running);
    let html = editor.html();
    assert!(!dialog_open(&html), "{html}");
    let viewport = html.find("class=\"editor-viewport\"").expect("viewport");
    let strip = html.find("class=\"job-strip\"").expect("strip");
    let footer = html.find("class=\"status-bar\"").expect("footer");
    assert!(viewport < strip && strip < footer, "{html}");
}

#[test]
fn the_master_image_is_suggested_with_its_own_name_and_unchecked_next_time() {
    let mut editor = hosted_on(Some(noted_room()));
    let dialog = editor.ctrl_e();
    // A ordem dos ouvintes não é a do DOM; as outras caixas já vêm marcadas.
    for target in dialog.of("change") {
        check_box(&editor.dom, target);
    }
    let dialog = rerender(&mut editor.dom).and(dialog);
    mouse(&editor.dom, "click", dialog.with_attr("class", CONFIRM));
    rerender(&mut editor.dom);
    let asked = editor.fakes.picker.asked();
    let name = "Cripta do Rei Afogado (mestre)".to_owned();
    assert_eq!(asked, [(name, SaveKind::Image(ImageFormat::Png))]);
    editor.ctrl_e();
    let html = editor.html();
    assert!(html.contains("Imagem do mestre"), "{html}");
    assert!(!html.contains("para os jogadores"), "{html}");
}
