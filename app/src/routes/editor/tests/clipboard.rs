//! Ctrl+C, X, V e D na moldura: colar no cursor e em outro mapa, um Ctrl+Z
//! por passo e os avisos do rodapé.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    AreaFill, Color, DocumentName, LayerId, MapDocument, Note, NoteIcon, NoteId, NoteText, Paint,
    PlacedObject, ShapeId, Wall, WallId, WallThickness,
};
use daidalos_core::geometry::{ShapeGeometry, WorldRect};
use dioxus::core::ElementId;
use dioxus::html::Modifiers;
use dioxus::prelude::*;
use tokio::time::Instant;
use uuid::Uuid;

use super::super::EditorFrame;
use super::super::autosave::MapSaving;
use super::drawing::{Hand, Snapshot, click, pan_one_cell, point, pointer, watched_frame};
use super::map_editing::{press, settle};
use crate::editor::map_editing::MapEditing;
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{Listeners, mount, mouse, rerender};
use crate::services::{IdSource, LibraryFailure};
use crate::state::MapAutosave;
use crate::test_support::SequentialIdSource;

const CTRL: Modifiers = Modifiers::CONTROL;

struct Scene {
    dom: VirtualDom,
    listeners: Listeners,
    frame: ElementId,
    viewport: ElementId,
    snapshot: Snapshot,
}

impl Scene {
    /// A moldura vazia, a origem do mundo em (−1, −1) da tela.
    fn empty() -> Self {
        let (mut dom, listeners, snapshot) = watched_frame();
        let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
        let frame = listeners.of("keydown")[0];
        pan_one_cell(&mut dom, viewport);
        Self {
            dom,
            listeners,
            frame,
            viewport,
            snapshot,
        }
    }

    /// Um barril em (2, 2), selecionado pela Selecionar.
    fn barrel() -> Self {
        let mut scene = Self::empty();
        mouse(
            &scene.dom,
            "click",
            scene.listeners.with_attr("title", "Objetos"),
        );
        rerender(&mut scene.dom);
        let tool = press(&mut scene.dom, scene.frame, "o", Modifiers::empty());
        mouse(&scene.dom, "click", tool.with_attr("title", "Barril"));
        rerender(&mut scene.dom);
        click(&mut scene.dom, scene.viewport, (210.0, 210.0));
        scene.key("v", Modifiers::empty());
        click(&mut scene.dom, scene.viewport, (210.0, 210.0));
        scene
    }

    fn key(&mut self, key: &str, modifiers: Modifiers) {
        press(&mut self.dom, self.frame, key, modifiers);
    }

    fn move_to(&mut self, at: (f64, f64)) {
        pointer(&mut self.dom, self.viewport, Hand::LEFT, ("mousemove", at));
    }

    fn objects(&self) -> Vec<PlacedObject> {
        objects_of(&self.snapshot.document())
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }
}

fn objects_of(document: &MapDocument) -> Vec<PlacedObject> {
    let layer = document.layer(LayerId::THIRD).expect("the objects layer");
    layer.objects().to_vec()
}

#[test]
fn ctrl_c_and_ctrl_v_paste_centered_on_the_cursor_and_select_the_copy() {
    let mut scene = Scene::barrel();
    scene.key("c", CTRL);
    scene.move_to((490.0, 350.0));
    scene.key("V", CTRL | Modifiers::SHIFT);
    let objects = scene.objects();
    assert_eq!(objects.len(), 2, "{objects:?}");
    assert_eq!(objects[1].position, point(6.0, 4.0));
    assert_ne!(objects[1].id, objects[0].id);
    let html = scene.html();
    assert!(html.contains("1 objeto selecionado"), "{html}");
}

#[test]
fn with_the_cursor_outside_the_map_the_copy_leaves_the_last_cursor_point() {
    let mut scene = Scene::barrel();
    scene.key("c", CTRL);
    scene.move_to((490.0, 350.0));
    mouse(
        &scene.dom,
        "mouseleave",
        scene.listeners.of("mouseleave")[0],
    );
    rerender(&mut scene.dom);
    scene.key("v", CTRL);
    // Sem `onresize` o viewport mede 0 x 0: o centro é o canto, (−1, −1).
    assert_eq!(scene.objects()[1].position, point(-1.0, -1.0));
}

#[test]
fn ctrl_v_from_the_hand_tool_switches_to_select_and_keeps_the_selection() {
    let mut scene = Scene::barrel();
    scene.key("c", CTRL);
    scene.key("h", Modifiers::empty());
    scene.move_to((490.0, 350.0));
    scene.key("v", CTRL);
    let html = scene.html();
    assert!(
        html.contains("aria-label=\"Selecionar (V)\" aria-pressed=\"true\""),
        "{html}"
    );
    assert!(html.contains("1 objeto selecionado"), "{html}");
}

#[test]
fn ctrl_c_without_a_selection_keeps_what_was_copied() {
    let mut scene = Scene::barrel();
    scene.key("c", CTRL);
    scene.key("Escape", Modifiers::empty());
    click(&mut scene.dom, scene.viewport, (700.0, 560.0));
    scene.key("c", CTRL);
    scene.move_to((490.0, 350.0));
    scene.key("v", CTRL);
    assert_eq!(scene.objects().len(), 2);
}

#[test]
fn ctrl_x_removes_the_selection_and_one_ctrl_z_brings_it_back() {
    let mut scene = Scene::barrel();
    scene.key("x", CTRL);
    assert_eq!(scene.objects().len(), 0);
    scene.key("z", CTRL);
    assert_eq!(scene.objects().len(), 1);
    scene.move_to((490.0, 350.0));
    scene.key("v", CTRL);
    assert_eq!(scene.objects().len(), 2);
}

#[test]
fn ctrl_v_with_nothing_copied_says_nothing() {
    let mut scene = Scene::empty();
    scene.move_to((490.0, 350.0));
    scene.key("v", CTRL);
    assert!(!scene.html().contains("Nada colado"));
}

#[test]
fn without_a_usable_layer_the_footer_names_the_kind_until_the_next_key() {
    let mut scene = Scene::barrel();
    scene.key("c", CTRL);
    let lock = scene.listeners.with_attr("aria-label", "Travar “Objetos”");
    mouse(&scene.dom, "click", lock);
    rerender(&mut scene.dom);
    scene.move_to((490.0, 350.0));
    scene.key("v", CTRL);
    let refusal = "Nada colado: não há camada de objetos visível e destravada.";
    let html = scene.html();
    assert!(html.contains(refusal), "{html}");
    assert_eq!(scene.objects().len(), 1);

    scene.key("Shift", Modifiers::SHIFT);
    assert!(!scene.html().contains(refusal));
}

#[test]
fn a_click_dismisses_the_refusal() {
    let mut scene = Scene::barrel();
    scene.key("c", CTRL);
    let lock = scene.listeners.with_attr("aria-label", "Travar “Objetos”");
    mouse(&scene.dom, "click", lock);
    rerender(&mut scene.dom);
    scene.key("v", CTRL);
    let frame_down = scene.listeners.of("mousedown");
    for target in frame_down {
        mouse(&scene.dom, "mousedown", target);
    }
    rerender(&mut scene.dom);
    let html = scene.html();
    assert!(!html.contains("Nada colado"), "{html}");
}

/// O mapa com uma forma e uma parede, a camada pedida ativa e o item dela
/// selecionado.
fn with_shape_and_wall(walls: bool) -> MapEditing {
    let name = DocumentName::new("Cripta").expect("valid name");
    let mut state = MapEditing::new(MapDocument::new(name));
    let bounds = WorldRect::from_corners(point(1.0, 1.0), point(3.0, 3.0));
    let shape = AreaFill::new(
        ShapeId::from_uuid(Uuid::from_u128(700)),
        ShapeGeometry::rect(bounds).expect("valid rect"),
        Some(Paint::Solid(Color::rgb(0x8a, 0x82, 0x73))),
        None,
    );
    let add = EditCommand::AddShape {
        layer: LayerId::FIRST,
        shape,
    };
    state.execute(add).expect("the floor takes it");
    let wall = Wall::new(
        WallId::from_uuid(Uuid::from_u128(800)),
        vec![point(1.0, 5.0), point(5.0, 5.0)],
        false,
        WallThickness::default(),
        Paint::Solid(Color::rgb(0x33, 0x33, 0x33)),
        Vec::new(),
    )
    .expect("valid wall");
    let add = EditCommand::AddWall {
        layer: LayerId::SECOND,
        wall,
    };
    state.execute(add).expect("the walls layer takes it");
    if walls {
        state.set_active_layer(LayerId::SECOND);
        state.select_walls(crate::editor::wall_selection::WallSelection {
            walls: vec![WallId::from_uuid(Uuid::from_u128(800))],
            openings: Vec::new(),
        });
    } else {
        state.set_active_layer(LayerId::FIRST);
        state.select(vec![ShapeId::from_uuid(Uuid::from_u128(700))]);
    }
    state
}

#[component]
fn SelectedFrame(walls: bool, snapshot: Snapshot) -> Element {
    let editing = use_signal(|| Some(with_shape_and_wall(walls)));
    let document = editing
        .read()
        .as_ref()
        .map(|state| state.document().clone());
    snapshot.keep(document);
    rsx! { EditorFrame { path: Vec::new(), editing, overlay: None } }
}

fn selected_frame(walls: bool) -> (VirtualDom, ElementId, Snapshot) {
    let snapshot = Snapshot::default();
    let props = SelectedFrameProps {
        walls,
        snapshot: snapshot.clone(),
    };
    let mut dom = VirtualDom::new_with_props(SelectedFrame, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    let ids: Arc<dyn IdSource> = Arc::new(SequentialIdSource::default());
    dom.provide_root_context(ids);
    let frame = mount(&mut dom).of("keydown")[0];
    (dom, frame, snapshot)
}

#[test]
fn ctrl_d_duplicates_a_shape_half_a_cell_away_without_touching_the_clipboard() {
    let (mut dom, frame, snapshot) = selected_frame(false);
    press(&mut dom, frame, "d", CTRL);
    let shapes = snapshot.shapes();
    assert_eq!(shapes.len(), 2, "{shapes:?}");
    assert_eq!(shapes[1].bounds().min(), point(1.5, 1.5));
    press(&mut dom, frame, "v", CTRL);
    assert_eq!(snapshot.shapes().len(), 2);
}

#[test]
fn ctrl_d_duplicates_a_wall() {
    let (mut dom, frame, snapshot) = selected_frame(true);
    press(&mut dom, frame, "d", CTRL);
    let document = snapshot.document();
    let layer = document.layer(LayerId::SECOND).expect("the walls layer");
    assert_eq!(layer.walls().len(), 2);
    assert_eq!(layer.walls()[1].points()[0], point(1.5, 5.5));
}

#[test]
fn the_selection_hint_cites_ctrl_c() {
    let (dom, ..) = selected_frame(false);
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("Ctrl+C copia"), "{html}");
}

/// Dois mapas, um de cada vez, sobre a mesma área de transferência da raiz.
#[component]
fn TwoMaps(open: Rc<RefCell<Option<Signal<u8>>>>) -> Element {
    use_context_provider(|| Signal::new(crate::editor::clipboard::Clipboard::default()));
    let which = use_signal(|| 0_u8);
    open.replace(Some(which));
    let snapshot = use_context::<Snapshot>();
    rsx! {
        for map in [which()] {
            OneMap { key: "{map}", walls: map == 0, snapshot: snapshot.clone() }
        }
    }
}

#[component]
fn OneMap(walls: bool, snapshot: Snapshot) -> Element {
    rsx! { SelectedFrame { walls, snapshot } }
}

#[test]
fn what_was_copied_in_one_map_pastes_in_another() {
    let open: Rc<RefCell<Option<Signal<u8>>>> = Rc::default();
    let mut dom = VirtualDom::new_with_props(TwoMaps, TwoMapsProps { open: open.clone() });
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    let ids: Arc<dyn IdSource> = Arc::new(SequentialIdSource::default());
    dom.provide_root_context(ids);
    let snapshot = Snapshot::default();
    dom.provide_root_context(snapshot.clone());
    let frame = mount(&mut dom).of("keydown")[0];
    press(&mut dom, frame, "c", CTRL);

    let mut which = open.borrow().expect("the host rendered");
    dom.in_runtime(|| which.set(1));
    let frame = rerender(&mut dom).of("keydown")[0];
    press(&mut dom, frame, "v", CTRL);
    let document = snapshot.document();
    let layer = document.layer(LayerId::SECOND).expect("the walls layer");
    assert_eq!(
        layer.walls().len(),
        2,
        "the copied wall joins the map's own"
    );
}

/// O mapa em conflito (salvamento parado) com uma forma selecionada.
#[component]
fn StoppedFrame(snapshot: Snapshot) -> Element {
    let editing = use_signal(|| Some(with_shape_and_wall(false)));
    let document = editing
        .read()
        .as_ref()
        .map(|state| state.document().clone());
    snapshot.keep(document);
    let autosave = use_signal(|| {
        let now = Instant::now();
        let mut autosave = MapAutosave::new(3, 0);
        autosave.edited(1, now);
        autosave.retry_now(now);
        let job = autosave.due(now).expect("due at once");
        autosave.failed(job, &LibraryFailure::VersionConflict, now);
        autosave
    });
    let saving = MapSaving {
        autosave,
        driver: None,
        on_reload: EventHandler::new(|()| {}),
        on_back: EventHandler::new(|()| {}),
    };
    rsx! { EditorFrame { path: Vec::new(), editing, overlay: None, saving: Some(saving) } }
}

#[test]
fn a_stopped_save_copies_but_neither_cuts_pastes_nor_duplicates() {
    let snapshot = Snapshot::default();
    let props = StoppedFrameProps {
        snapshot: snapshot.clone(),
    };
    let mut dom = VirtualDom::new_with_props(StoppedFrame, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    let ids: Arc<dyn IdSource> = Arc::new(SequentialIdSource::default());
    dom.provide_root_context(ids);
    let clipboard = dom.in_scope(ScopeId::ROOT, || {
        provide_context(Signal::new(crate::editor::clipboard::Clipboard::default()))
    });
    let frame = mount(&mut dom).of("keydown")[0];
    press(&mut dom, frame, "c", CTRL);
    let copied = dom.in_runtime(|| clipboard.peek().clone());
    assert_ne!(copied, crate::editor::clipboard::Clipboard::Empty);
    for key in ["x", "v", "d"] {
        press(&mut dom, frame, key, CTRL);
    }
    assert_eq!(snapshot.shapes().len(), 1);
}

/// Uma nota selecionada, para colar depois de trocar para a ferramenta Nota.
fn with_note() -> MapEditing {
    let name = DocumentName::new("Cripta").expect("valid name");
    let mut state = MapEditing::new(MapDocument::new(name));
    let note = Note {
        id: NoteId::from_uuid(Uuid::from_u128(900)),
        position: point(2.0, 2.0),
        text: NoteText::default(),
        icon: NoteIcon::Note,
        color: Color::rgb(0xd8, 0xb2, 0x5a),
    };
    let add = EditCommand::AddNotes {
        layer: LayerId::FIFTH,
        notes: vec![note.clone()],
    };
    state.execute(add).expect("the notes layer takes it");
    state.set_active_layer(LayerId::FIFTH);
    state.select_note(note.id);
    state
}

#[component]
fn NoteFrame(snapshot: Snapshot) -> Element {
    let editing = use_signal(|| Some(with_note()));
    let document = editing
        .read()
        .as_ref()
        .map(|state| state.document().clone());
    snapshot.keep(document);
    rsx! { EditorFrame { path: Vec::new(), editing, overlay: None } }
}

#[tokio::test]
async fn a_note_pasted_from_the_note_tool_stays_selected_in_select() {
    let snapshot = Snapshot::default();
    let props = NoteFrameProps {
        snapshot: snapshot.clone(),
    };
    let mut dom = VirtualDom::new_with_props(NoteFrame, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    let ids: Arc<dyn IdSource> = Arc::new(SequentialIdSource::default());
    dom.provide_root_context(ids);
    let frame = mount(&mut dom).of("keydown")[0];
    press(&mut dom, frame, "c", CTRL);
    press(&mut dom, frame, "n", Modifiers::empty());
    settle(&mut dom).await;
    press(&mut dom, frame, "v", CTRL);
    settle(&mut dom).await;
    let document = snapshot.document();
    let layer = document.layer(LayerId::FIFTH).expect("the notes layer");
    assert_eq!(layer.notes().len(), 2);
    let html = dioxus_ssr::render(&dom);
    assert!(
        html.contains("Arraste para mover · Del apaga · Ctrl+C copia"),
        "{html}"
    );
}
