//! Marcar a área pelo editor: o diálogo leva ao mapa, o arraste vira o
//! retângulo e "Usar esta área" grava num passo de undo.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{ExportArea, MapDocument};
use daidalos_core::geometry::CellCoord;
use dioxus::core::ElementId;
use dioxus::html::Modifiers;
use dioxus::prelude::*;

use super::super::EditorFrame;
use super::drawing::{Hand, drag, pointer};
use crate::editor::export_options::ExportMemory;
use crate::editor::export_options::fixtures::room_map;
use crate::editor::map_editing::MapEditing;
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{Listeners, mount, mouse, press_with, rerender};
use crate::services::{
    InMemoryExportSink, InMemoryObjectStore, InMemoryTextureStore, ScriptedSavePicker,
};
use crate::state::{ExportDriver, ExportExecutor, ExportPorts, ExportStatus};

/// Guarda os trabalhos sem rodar.
#[derive(Default)]
struct HeldJobs(Mutex<Vec<Box<dyn FnOnce() + Send>>>);

impl ExportExecutor for HeldJobs {
    fn run(&self, job: Box<dyn FnOnce() + Send>) {
        let mut jobs = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        jobs.push(job);
    }
}

/// O documento depois de cada render e quantas vezes ele mudou.
#[derive(Clone, Default)]
struct Seen(Rc<RefCell<Vec<MapDocument>>>);

impl PartialEq for Seen {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[component]
fn HostedFrame(seen: Seen, marked: Option<ExportArea>) -> Element {
    let status = use_context_provider(|| Signal::new(ExportStatus::default()));
    let memory = use_context_provider(|| Signal::new(ExportMemory::default()));
    use_context_provider(move || {
        let ports = ExportPorts {
            picker: Arc::new(ScriptedSavePicker::new(Vec::new())),
            sink: Arc::new(InMemoryExportSink::default()),
            textures: Arc::new(InMemoryTextureStore::default()),
            objects: Arc::new(InMemoryObjectStore::default()),
            executor: Arc::new(HeldJobs::default()),
        };
        ExportDriver::new(ports, status, memory)
    });
    let editing = use_signal(move || {
        let mut map = room_map(10, 6);
        let command = EditCommand::SetExportArea { area: marked };
        command.apply(&mut map).expect("the area is set");
        Some(MapEditing::new(map))
    });
    let document = editing
        .read()
        .as_ref()
        .map(|state| state.document().clone());
    if let Some(document) = document
        && seen.0.borrow().last() != Some(&document)
    {
        seen.0.borrow_mut().push(document);
    }
    rsx! { EditorFrame { path: Vec::new(), editing, overlay: None } }
}

struct Scene {
    dom: VirtualDom,
    seen: Seen,
    frame: ElementId,
    viewport: ElementId,
    /// Os ouvintes do último render que criou algum.
    fresh: Listeners,
}

fn scene(marked: Option<ExportArea>) -> Scene {
    let seen = Seen::default();
    let props = HostedFrameProps {
        seen: seen.clone(),
        marked,
    };
    let mut dom = VirtualDom::new_with_props(HostedFrame, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    let listeners = mount(&mut dom);
    Scene {
        frame: listeners.of("keydown")[0],
        viewport: listeners.with_attr("aria-label", "Viewport do mapa"),
        fresh: listeners,
        dom,
        seen,
    }
}

impl Scene {
    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    fn press(&mut self, key: Key, modifiers: Modifiers) {
        press_with(&self.dom, self.frame, key, modifiers);
        self.fresh = rerender(&mut self.dom);
    }

    fn character(&mut self, key: &str, modifiers: Modifiers) {
        self.press(Key::Character(key.to_owned()), modifiers);
    }

    fn click(&mut self, target: ElementId) {
        mouse(&self.dom, "click", target);
        self.fresh = rerender(&mut self.dom);
    }

    fn drag(&mut self, from: (f64, f64), to: (f64, f64)) {
        drag(&mut self.dom, self.viewport, Hand::LEFT, [from, to]);
    }

    fn area(&self) -> Option<ExportArea> {
        let seen = self.seen.0.borrow();
        seen.last().expect("the frame rendered").export_area()
    }

    fn versions(&self) -> usize {
        self.seen.0.borrow().len()
    }
}

/// Abre o diálogo de uma cena nova a cada botão até `wanted` valer: a ordem
/// dos ouvintes não é a do DOM.
fn after_dialog_click(marked: Option<ExportArea>, wanted: fn(&Scene) -> bool) -> Scene {
    for index in 0.. {
        let mut scene = scene(marked);
        scene.character("e", Modifiers::CONTROL);
        let target = scene.fresh.of("click")[index];
        scene.click(target);
        if wanted(&scene) {
            return scene;
        }
    }
    unreachable!("the range has no end")
}

fn marking(marked: Option<ExportArea>) -> Scene {
    after_dialog_click(marked, |scene| scene.html().contains(MARKING))
}

const MARKING: &str = "export-area-bar";
const DIALOG: &str = "id=\"export-title\"";
const BORDER: &str = "class=\"export-area-outline\"";

fn area(x: i32, y: i32, columns: u32, rows: u32) -> ExportArea {
    ExportArea::new(CellCoord::new(x, y), columns, rows).expect("valid area")
}

/// De (0,4; 0,4) a (3,2; 2,1) no mundo, com a câmera na origem a 100 %.
const ROOM: [(f64, f64); 2] = [(28.0, 28.0), (224.0, 147.0)];

#[test]
fn mark_area_closes_the_dialog_and_shows_the_bar() {
    let scene = marking(None);
    let html = scene.html();
    assert!(!html.contains(DIALOG), "{html}");
    assert!(html.contains("Usar esta área"), "{html}");
}

#[test]
fn using_the_area_writes_it_reopens_the_dialog_and_ctrl_z_undoes() {
    let mut scene = marking(None);
    scene.drag(ROOM[0], ROOM[1]);
    assert!(scene.html().contains("4 × 3 células"), "{}", scene.html());
    assert_eq!(scene.area(), None);

    scene.press(Key::Enter, Modifiers::empty());
    let html = scene.html();
    assert_eq!(scene.area(), Some(area(0, 0, 4, 3)));
    assert!(html.contains(DIALOG) && !html.contains(MARKING), "{html}");
    let marked = html.split("<button").find(|b| b.contains(">Área marcada<"));
    assert!(
        marked.is_some_and(|b| b.contains("aria-checked=\"true\"")),
        "{html}"
    );

    let dialog = scene.fresh.of("keydown")[0];
    press_with(&scene.dom, dialog, Key::Escape, Modifiers::empty());
    scene.fresh = rerender(&mut scene.dom);
    assert!(scene.html().contains(BORDER), "{}", scene.html());
    scene.character("z", Modifiers::CONTROL);
    assert_eq!(scene.area(), None);
    assert!(!scene.html().contains(BORDER), "{}", scene.html());
}

#[test]
fn adjusting_starts_from_the_marked_area_and_dragging_a_handle_changes_it() {
    let mut scene = marking(Some(area(0, 0, 4, 3)));
    scene.drag((280.0, 210.0), (420.0, 350.0));
    scene.press(Key::Enter, Modifiers::empty());
    assert_eq!(scene.area(), Some(area(0, 0, 6, 5)));
}

#[test]
fn cancelling_reopens_the_dialog_without_touching_the_map() {
    let mut scene = marking(None);
    scene.drag(ROOM[0], ROOM[1]);
    scene.press(Key::Escape, Modifiers::empty());
    let html = scene.html();
    assert!(html.contains(DIALOG) && !html.contains(MARKING), "{html}");
    assert_eq!((scene.versions(), scene.area()), (1, None));
}

#[test]
fn escape_in_the_middle_of_a_drag_returns_to_the_previous_rectangle() {
    let mut scene = marking(Some(area(0, 0, 4, 3)));
    let (dom, viewport) = (&mut scene.dom, scene.viewport);
    pointer(dom, viewport, Hand::LEFT, ("mousedown", (280.0, 210.0)));
    pointer(dom, viewport, Hand::LEFT, ("mousemove", (420.0, 350.0)));
    assert!(scene.html().contains("6 × 5 células"), "{}", scene.html());
    scene.press(Key::Escape, Modifiers::empty());
    let html = scene.html();
    assert!(html.contains("4 × 3 células"), "{html}");
    assert!(html.contains(MARKING) && !html.contains(DIALOG), "{html}");
}

#[test]
fn enter_without_a_rectangle_stays_in_the_mode() {
    let mut scene = marking(None);
    scene.press(Key::Enter, Modifiers::empty());
    let html = scene.html();
    assert!(html.contains(MARKING) && !html.contains(DIALOG), "{html}");
}

#[test]
fn tool_keys_and_history_stand_still_while_marking() {
    let mut scene = marking(Some(area(0, 0, 4, 3)));
    scene.character("r", Modifiers::empty());
    scene.character("e", Modifiers::CONTROL);
    scene.character("z", Modifiers::CONTROL);
    let html = scene.html();
    assert!(
        html.contains("aria-label=\"Selecionar (V)\" aria-pressed=\"true\""),
        "{html}"
    );
    assert!(!html.contains(DIALOG), "{html}");
    assert_eq!(scene.area(), Some(area(0, 0, 4, 3)));
}

#[test]
fn arrows_and_the_right_button_still_move_the_view() {
    let mut scene = marking(Some(area(0, 0, 4, 3)));
    let before = scene.html();
    scene.press(Key::ArrowRight, Modifiers::empty());
    assert_ne!(scene.html(), before);
}

#[test]
fn remove_area_takes_it_out_and_keeps_the_dialog_open() {
    let marked = Some(area(0, 0, 4, 3));
    let scene = after_dialog_click(marked, |scene| scene.area().is_none());
    let html = scene.html();
    assert!(html.contains(DIALOG) && !html.contains(BORDER), "{html}");
}
