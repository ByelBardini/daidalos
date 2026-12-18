//! A ferramenta Nota e a Selecionar numa camada de Notas, na moldura: criar,
//! selecionar, mover e apagar, um Ctrl+Z por gesto.

use daidalos_core::document::{LayerId, Note};
use dioxus::core::ElementId;
use dioxus::html::Modifiers;
use dioxus::prelude::*;

use super::drawing::{Hand, Snapshot, click, drag, pan_one_cell, point, pointer, watched_frame};
use super::map_editing::{press, settle};
use crate::routes::library::fixtures::dom_events::{Listeners, mouse, rerender};

struct Scene {
    dom: VirtualDom,
    frame: ElementId,
    viewport: ElementId,
    snapshot: Snapshot,
    listeners: Listeners,
}

/// A moldura com a origem do mundo em (−1, −1) da tela, `layer` ativa e a
/// tecla N apertada.
fn scene_on(layer: &str) -> Scene {
    let (mut dom, listeners, snapshot) = watched_frame();
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    let frame = listeners.of("keydown")[0];
    pan_one_cell(&mut dom, viewport);
    mouse(&dom, "click", listeners.with_attr("title", layer));
    rerender(&mut dom);
    press(&mut dom, frame, "n", Modifiers::empty());
    Scene {
        dom,
        frame,
        viewport,
        snapshot,
        listeners,
    }
}

fn scene() -> Scene {
    scene_on("Notas")
}

const PIN: (f64, f64) = (210.0, 210.0);
const EMPTY: (f64, f64) = (560.0, 490.0);
const FRAME: &str = "class=\"note-selection\"";

/// Uma nota em (2, 2), selecionada por ter acabado de nascer.
fn one_note() -> Scene {
    let mut scene = scene();
    scene.click(PIN);
    scene
}

impl Scene {
    fn notes(&self) -> Vec<Note> {
        let document = self.snapshot.document();
        let layer = document.layer(LayerId::FIFTH).expect("the notes layer");
        layer.notes().to_vec()
    }

    fn click(&mut self, at: (f64, f64)) {
        click(&mut self.dom, self.viewport, at);
    }

    fn drag(&mut self, from: (f64, f64), to: (f64, f64)) {
        drag(&mut self.dom, self.viewport, Hand::LEFT, [from, to]);
    }

    fn mouse_at(&mut self, name: &str, at: (f64, f64)) {
        pointer(&mut self.dom, self.viewport, Hand::LEFT, (name, at));
    }

    fn key(&mut self, key: &str, modifiers: Modifiers) {
        press(&mut self.dom, self.frame, key, modifiers);
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }
}

fn tool_button(html: &str) -> &str {
    html.split("<button")
        .find(|piece| piece.contains("aria-label=\"Nota (N)\""))
        .expect("the note button is in the bar")
}

#[test]
fn n_picks_the_tool_with_its_hint() {
    let html = scene().html();
    assert!(
        tool_button(&html).contains("aria-pressed=\"true\""),
        "{html}"
    );
    assert!(html.contains("Clique para pôr uma nota"), "{html}");
}

#[test]
fn a_click_on_the_empty_map_adds_a_selected_note_at_the_snapped_point() {
    let mut scene = scene();
    scene.click((294.0, 413.0));
    let notes = scene.notes();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0].position, point(3.0, 5.0));
    assert_eq!(notes[0].color.to_hex(), "#d8b25a");
    let html = scene.html();
    assert!(html.contains(FRAME), "{html}");
    assert!(html.contains("Arraste para mover · Del apaga"), "{html}");
    scene.key("z", Modifiers::CONTROL);
    assert_eq!(scene.notes(), Vec::new());
}

#[test]
fn alt_places_the_note_off_the_snap() {
    let mut scene = scene();
    let alt = Hand {
        modifiers: Modifiers::ALT,
        ..Hand::LEFT
    };
    pointer(
        &mut scene.dom,
        scene.viewport,
        alt,
        ("mousedown", (245.0, 210.0)),
    );
    assert_eq!(scene.notes()[0].position, point(2.5, 2.0));
}

#[test]
fn dragging_a_pin_two_cells_is_one_step_and_ctrl_z_brings_it_back() {
    let mut scene = one_note();
    scene.drag(PIN, (350.0, 210.0));
    assert_eq!(scene.notes().len(), 1);
    assert_eq!(scene.notes()[0].position, point(4.0, 2.0));
    scene.key("z", Modifiers::CONTROL);
    assert_eq!(scene.notes()[0].position, point(2.0, 2.0));
}

#[test]
fn the_preview_follows_the_cursor_before_the_button_is_released() {
    let mut scene = one_note();
    scene.mouse_at("mousedown", PIN);
    scene.mouse_at("mousemove", (350.0, 210.0));
    // No viewport 0 × 0 do SSR o culling tira o pino; a moldura vai com ele.
    let html = scene.html();
    assert!(
        html.contains("class=\"note-selection\" x=\"330\" y=\"190\""),
        "{html}"
    );
    assert_eq!(scene.notes()[0].position, point(2.0, 2.0));
}

#[test]
fn a_click_on_a_pin_selects_it_without_a_command() {
    let mut scene = one_note();
    scene.key("Escape", Modifiers::empty());
    scene.click(PIN);
    assert!(scene.html().contains(FRAME));
    // O único passo de undo é o que criou a nota.
    scene.key("z", Modifiers::CONTROL);
    assert_eq!(scene.notes(), Vec::new());
}

#[test]
fn escape_clears_the_note_selection() {
    let mut scene = one_note();
    scene.key("Escape", Modifiers::empty());
    let html = scene.html();
    assert!(!html.contains(FRAME), "{html}");
}

#[test]
fn delete_and_backspace_remove_the_note_and_ctrl_z_brings_it_back() {
    for key in ["Delete", "Backspace"] {
        let mut scene = one_note();
        let before = scene.notes();
        scene.key(key, Modifiers::empty());
        assert_eq!(scene.notes(), Vec::new(), "{key}");
        scene.key("z", Modifiers::CONTROL);
        assert_eq!(scene.notes(), before, "{key}");
    }
}

#[test]
fn select_picks_and_drags_a_pin_and_a_click_on_the_empty_map_clears() {
    let mut scene = one_note();
    scene.key("v", Modifiers::empty());
    scene.click(PIN);
    assert!(scene.html().contains(FRAME));
    scene.drag(PIN, (350.0, 210.0));
    assert_eq!(scene.notes()[0].position, point(4.0, 2.0));
    scene.click(EMPTY);
    assert!(!scene.html().contains(FRAME));
    assert_eq!(scene.notes().len(), 1, "select never creates a note");
}

// A seleção cai num efeito, que só roda com o `settle`.
#[tokio::test]
async fn switching_the_tool_clears_the_selection() {
    for key in ["v", "h"] {
        let mut scene = scene();
        settle(&mut scene.dom).await;
        scene.click(PIN);
        settle(&mut scene.dom).await;
        assert!(scene.html().contains(FRAME), "{key}: selected before");
        scene.key(key, Modifiers::empty());
        settle(&mut scene.dom).await;
        assert!(!scene.html().contains(FRAME), "{key}");
    }
}

#[test]
fn switching_the_layer_clears_the_selection() {
    let mut scene = one_note();
    mouse(
        &scene.dom,
        "click",
        scene.listeners.with_attr("title", "Chão"),
    );
    rerender(&mut scene.dom);
    assert!(!scene.html().contains(FRAME));
}

#[test]
fn an_undo_in_the_middle_of_the_drag_gives_it_up() {
    let mut scene = one_note();
    scene.drag(PIN, (350.0, 210.0));
    scene.mouse_at("mousedown", (350.0, 210.0));
    scene.mouse_at("mousemove", (490.0, 210.0));
    scene.key("z", Modifiers::CONTROL);
    scene.mouse_at("mouseup", (490.0, 210.0));
    assert_eq!(scene.notes()[0].position, point(2.0, 2.0));
}

#[test]
fn leaving_the_viewport_gives_the_drag_up() {
    let mut scene = one_note();
    scene.mouse_at("mousedown", PIN);
    scene.mouse_at("mousemove", (350.0, 210.0));
    scene.mouse_at("mouseleave", (350.0, 210.0));
    scene.mouse_at("mouseup", (350.0, 210.0));
    assert_eq!(scene.notes()[0].position, point(2.0, 2.0));
}

#[test]
fn outside_a_notes_layer_the_tool_is_disabled_and_says_why() {
    let mut scene = scene_on("Chão");
    let html = scene.html();
    assert!(tool_button(&html).contains(" disabled"), "{html}");
    assert!(
        html.contains("Notas só vão numa camada de notas."),
        "{html}"
    );
    scene.click(PIN);
    assert_eq!(scene.notes(), Vec::new());
}

#[test]
fn a_locked_or_hidden_notes_layer_gets_no_gesture_and_says_why() {
    const CASES: [(&str, &str); 2] = [
        ("Travar “Notas”", "A camada “Notas” está travada"),
        ("Ocultar “Notas”", "A camada “Notas” está oculta"),
    ];
    for (action, reason) in CASES {
        let mut scene = scene();
        mouse(
            &scene.dom,
            "click",
            scene.listeners.with_attr("aria-label", action),
        );
        rerender(&mut scene.dom);
        scene.click(PIN);
        let html = scene.html();
        assert!(tool_button(&html).contains(" disabled"), "{action}: {html}");
        assert!(html.contains(reason), "{action}: {html}");
        assert_eq!(scene.notes(), Vec::new(), "{action}");
    }
}
