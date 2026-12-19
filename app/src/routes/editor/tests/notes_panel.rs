//! A seção Notas na moldura: a lista segue o documento, o clique leva ao pino
//! e o arraste reordena, um Ctrl+Z por troca.

use daidalos_core::document::{LayerId, Note};
use dioxus::core::ElementId;
use dioxus::html::Modifiers;
use dioxus::prelude::*;

use super::drawing::{Snapshot, click, pan_one_cell, watched_frame};
use super::map_editing::{press, settle};
use crate::routes::library::fixtures::dom_events::{Listeners, drag, mouse, rerender};

struct Scene {
    dom: VirtualDom,
    frame: ElementId,
    viewport: ElementId,
    snapshot: Snapshot,
    listeners: Option<Listeners>,
}

const FIRST: (f64, f64) = (210.0, 210.0);
const SECOND: (f64, f64) = (350.0, 210.0);
const THIRD: (f64, f64) = (490.0, 210.0);
const CARD: &str = "class=\"note-card\"";
// No SSR o viewport tem 0 × 0: centrado, o pino fica na origem da tela.
const CENTERED: &str = "class=\"note-selection\" x=\"-20\" y=\"-20\"";

/// A moldura com a camada de Notas ativa e a ferramenta Nota.
async fn scene() -> Scene {
    let (mut dom, listeners, snapshot) = watched_frame();
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    let frame = listeners.of("keydown")[0];
    pan_one_cell(&mut dom, viewport);
    mouse(&dom, "click", listeners.with_attr("title", "Notas"));
    let listeners = rerender(&mut dom).and(listeners);
    let mut scene = Scene {
        dom,
        frame,
        viewport,
        snapshot,
        listeners: Some(listeners),
    };
    settle(&mut scene.dom).await;
    scene.key("n").await;
    scene
}

/// Três notas, em (2, 2), (4, 2) e (6, 2), e nenhuma selecionada.
async fn three_notes() -> Scene {
    let mut scene = scene().await;
    for at in [FIRST, SECOND, THIRD] {
        let newer = click(&mut scene.dom, scene.viewport, at);
        scene.keep(newer);
    }
    scene.key("Escape").await;
    scene.key("h").await;
    scene
}

impl Scene {
    fn keep(&mut self, newer: Listeners) {
        let older = self.listeners.take();
        self.listeners = Some(match older {
            Some(older) => newer.and(older),
            None => newer,
        });
    }

    fn element(&self, attribute: &str, value: &str) -> ElementId {
        let listeners = self.listeners.as_ref().expect("the frame mounted");
        listeners.with_attr(attribute, value)
    }

    fn press_button(&self, label: &str) {
        mouse(&self.dom, "click", self.element("aria-label", label));
    }

    async fn settle(&mut self) {
        let newer = rerender(&mut self.dom);
        self.keep(newer);
        settle(&mut self.dom).await;
    }

    async fn key(&mut self, key: &str) {
        let newer = press(&mut self.dom, self.frame, key, Modifiers::empty());
        self.keep(newer);
        self.settle().await;
    }

    fn notes(&self) -> Vec<Note> {
        let document = self.snapshot.document();
        let layer = document.layer(LayerId::FIFTH).expect("the notes layer");
        layer.notes().to_vec()
    }

    fn ids(&self) -> Vec<daidalos_core::document::NoteId> {
        self.notes().iter().map(|note| note.id).collect()
    }

    fn row(&self, number: usize) -> ElementId {
        self.element("data-note-row", &number.to_string())
    }

    async fn open(&mut self, number: usize) {
        mouse(&self.dom, "click", self.row(number));
        self.settle().await;
    }

    async fn lock(&mut self) {
        self.press_button("Travar “Notas”");
        self.settle().await;
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }
}

#[tokio::test]
async fn the_section_lists_the_notes_of_the_map() {
    let html = three_notes().await.html();
    assert_eq!(html.matches("class=\"notes-row\"").count(), 3, "{html}");
    assert!(html.contains("Sem texto"), "{html}");
}

#[tokio::test]
async fn clicking_a_row_centers_the_pin_and_opens_its_card_with_select() {
    let mut scene = three_notes().await;
    scene.open(3).await;
    let html = scene.html();
    assert!(html.contains(CENTERED), "{html}");
    assert!(html.contains(CARD), "{html}");
    assert!(html.contains(">Nota 3<"), "{html}");
    assert!(html.contains("Arraste para mover · Del apaga"), "{html}");
    let select = html
        .split("<button")
        .find(|piece| piece.contains("aria-label=\"Selecionar (V)\""))
        .expect("the select button");
    assert!(select.contains("aria-pressed=\"true\""), "{html}");
}

#[tokio::test]
async fn clicking_a_row_keeps_the_note_tool() {
    let mut scene = three_notes().await;
    scene.key("n").await;
    scene.open(2).await;
    let html = scene.html();
    assert!(html.contains(">Nota 2<"), "{html}");
    assert!(
        html.contains("aria-label=\"Nota (N)\" aria-pressed=\"true\""),
        "{html}"
    );
}

// A seleção que atravessa a troca pela lista não atravessa a seguinte.
#[tokio::test]
async fn switching_the_tool_after_the_jump_still_closes_the_card() {
    let mut scene = three_notes().await;
    scene.open(3).await;
    scene.key("n").await;
    let html = scene.html();
    assert!(!html.contains(CARD), "{html}");
}

#[tokio::test]
async fn clicking_a_row_of_another_layer_activates_it() {
    let mut scene = three_notes().await;
    let floor = scene.element("title", "Chão");
    mouse(&scene.dom, "click", floor);
    scene.settle().await;
    scene.open(1).await;
    let html = scene.html();
    assert!(html.contains(">Nota 1<"), "{html}");
}

#[tokio::test]
async fn a_locked_layer_only_centers() {
    let mut scene = three_notes().await;
    scene.lock().await;
    scene.open(3).await;
    let html = scene.html();
    assert!(!html.contains(CARD), "{html}");
    assert!(!html.contains("class=\"note-selection\""), "{html}");
    assert!(
        html.contains("aria-label=\"Mão (H)\" aria-pressed=\"true\""),
        "{html}"
    );
    assert!(
        html.contains("note-pin"),
        "centered, the third pin is in view: {html}"
    );
}

#[tokio::test]
async fn dragging_the_third_row_onto_the_first_renumbers_and_ctrl_z_brings_it_back() {
    let mut scene = three_notes().await;
    let before = scene.ids();
    let third = scene.element("data-note-item", "3");
    let first = scene.element("data-note-item", "1");
    drag(&scene.dom, "dragstart", third);
    drag(&scene.dom, "drop", first);
    scene.settle().await;
    assert_eq!(scene.ids(), [before[2], before[0], before[1]]);
    let newer = press(&mut scene.dom, scene.frame, "z", Modifiers::CONTROL);
    scene.keep(newer);
    assert_eq!(scene.ids(), before);
}

#[tokio::test]
async fn hiding_the_layer_empties_the_list_and_keeps_the_section() {
    let mut scene = three_notes().await;
    scene.press_button("Ocultar “Notas”");
    scene.settle().await;
    let html = scene.html();
    assert!(html.contains("Nenhuma nota neste mapa."), "{html}");
}

#[tokio::test]
async fn a_map_without_a_notes_layer_has_no_section() {
    let mut scene = three_notes().await;
    scene.press_button("Apagar a camada “Notas”");
    scene.settle().await;
    let html = scene.html();
    assert!(!html.contains("notes-panel"), "{html}");
}
