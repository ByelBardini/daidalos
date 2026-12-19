//! O cartão da nota na moldura: abre no pino selecionado, o texto vira um
//! passo de undo ao sair do campo, ícone e cor valem na hora e o texto
//! comprido demais segura o cartão.

use std::rc::Rc;

use daidalos_core::document::{LayerId, Note, NoteIcon};
use dioxus::core::ElementId;
use dioxus::html::geometry::PixelsSize;
use dioxus::html::{
    Modifiers, PlatformEventData, SerializedFocusData, SerializedHtmlEventConverter,
    SerializedResizeData, set_event_converter,
};
use dioxus::prelude::*;

use super::drawing::{Hand, Snapshot, click, pan_one_cell, pointer, watched_frame};
use super::map_editing::{press, settle};
use crate::routes::library::fixtures::dom_events::{
    Listeners, mouse, press_with, rerender, type_text,
};

struct Scene {
    dom: VirtualDom,
    frame: ElementId,
    viewport: ElementId,
    snapshot: Snapshot,
    listeners: Option<Listeners>,
}

const PIN: (f64, f64) = (210.0, 210.0);
const EMPTY: (f64, f64) = (560.0, 490.0);
const CARD: &str = "class=\"note-card\"";

/// A moldura com a camada de Notas ativa, a ferramenta Nota e nenhuma nota.
// A troca de ferramenta limpa a seleção por efeito: ele roda aqui, antes de
// haver nota.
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
    scene.key("n");
    settle(&mut scene.dom).await;
    scene
}

/// Uma nota em (2, 2), com o cartão aberto por ter acabado de nascer.
async fn one_note() -> Scene {
    let mut scene = scene().await;
    scene.click(PIN);
    scene
}

impl Scene {
    fn notes(&self) -> Vec<Note> {
        let document = self.snapshot.document();
        let layer = document.layer(LayerId::FIFTH).expect("the notes layer");
        layer.notes().to_vec()
    }

    fn texts(&self) -> Vec<String> {
        let notes = self.notes().into_iter();
        notes.map(|note| note.text.as_str().to_owned()).collect()
    }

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

    fn click(&mut self, at: (f64, f64)) {
        let newer = click(&mut self.dom, self.viewport, at);
        self.keep(newer);
    }

    fn mouse_at(&mut self, name: &str, at: (f64, f64)) {
        let newer = pointer(&mut self.dom, self.viewport, Hand::LEFT, (name, at));
        self.keep(newer);
    }

    fn key(&mut self, key: &str) {
        let newer = press(&mut self.dom, self.frame, key, Modifiers::empty());
        self.keep(newer);
    }

    fn undo(&mut self) {
        let newer = press(&mut self.dom, self.frame, "z", Modifiers::CONTROL);
        self.keep(newer);
    }

    /// O `resize` como o desktop o entrega: borbulhando pela árvore virtual.
    fn resize(&mut self, target: ElementId, (width, height): (f64, f64)) {
        set_event_converter(Box::new(SerializedHtmlEventConverter));
        let size = PixelsSize::new(width, height);
        let measured = SerializedResizeData::new(size, size);
        let data = PlatformEventData::new(Box::new(measured));
        let event = Event::new(erased(data), true);
        self.dom.runtime().handle_event("resize", event, target);
        let newer = rerender(&mut self.dom);
        self.keep(newer);
    }

    fn grid(&self) -> String {
        let html = self.html();
        let (_, path) = html
            .split_once("class=\"viewport-grid\" d=\"")
            .expect("a grid");
        path.split('"').next().unwrap_or_default().to_owned()
    }

    fn field(&self) -> ElementId {
        self.element("aria-label", "Texto da nota")
    }

    fn write(&mut self, text: &str) {
        type_text(&self.dom, self.field(), text);
        let newer = rerender(&mut self.dom);
        self.keep(newer);
    }

    fn blur(&mut self) {
        set_event_converter(Box::new(SerializedHtmlEventConverter));
        let data = PlatformEventData::new(Box::new(SerializedFocusData::default()));
        let event = Event::new(erased(data), false);
        self.dom.runtime().handle_event("blur", event, self.field());
        let newer = rerender(&mut self.dom);
        self.keep(newer);
    }

    fn field_key(&mut self, key: Key, modifiers: Modifiers) {
        press_with(&self.dom, self.field(), key, modifiers);
        let newer = rerender(&mut self.dom);
        self.keep(newer);
    }

    fn press_button(&mut self, attribute: &str, value: &str) {
        mouse(&self.dom, "click", self.element(attribute, value));
        let newer = rerender(&mut self.dom);
        self.keep(newer);
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }
}

fn erased(data: PlatformEventData) -> Rc<dyn std::any::Any> {
    Rc::new(data)
}

// Regressão: o `resize` do cartão subia ao viewport, que passava a desenhar o
// grid só num canto do tamanho do cartão.
#[tokio::test]
async fn measuring_the_card_keeps_the_grid_of_the_whole_viewport() {
    let mut scene = one_note().await;
    scene.resize(scene.viewport, (956.0, 718.0));
    let whole = scene.grid();
    scene.resize(scene.element("aria-label", "Nota 1"), (288.0, 300.0));
    assert_eq!(scene.grid(), whole);
}

#[tokio::test]
async fn creating_a_note_opens_its_card_asking_for_the_focus() {
    let html = one_note().await.html();
    assert!(html.contains(CARD), "{html}");
    assert!(html.contains(">Nota 1<"), "{html}");
    assert!(html.contains("data-focus=\"true\""), "{html}");
    assert!(html.contains("0 / 2.000"), "{html}");
}

#[tokio::test]
async fn without_a_selected_note_there_is_no_card() {
    let html = scene().await.html();
    assert!(!html.contains(CARD), "{html}");
}

#[tokio::test]
async fn typing_changes_nothing_until_the_field_is_left() {
    let mut scene = one_note().await;
    scene.write("Cofre do rei");
    assert_eq!(scene.texts(), [""]);
    assert!(scene.html().contains("12 / 2.000"));
}

#[tokio::test]
async fn leaving_the_field_is_one_step() {
    let mut scene = one_note().await;
    scene.write("Cofre");
    scene.write("Cofre do rei");
    scene.blur();
    assert_eq!(scene.texts(), ["Cofre do rei"]);
    scene.undo();
    assert_eq!(scene.texts(), [""]);
}

#[tokio::test]
async fn leaving_the_field_without_a_change_is_no_step() {
    let mut scene = one_note().await;
    scene.write("Cofre");
    scene.write("");
    scene.blur();
    scene.undo();
    assert_eq!(scene.notes(), Vec::new(), "the only step is the creation");
}

#[tokio::test]
async fn escape_in_the_field_drops_the_draft_and_closes() {
    let mut scene = one_note().await;
    scene.write("Cofre");
    scene.field_key(Key::Escape, Modifiers::empty());
    assert_eq!(scene.texts(), [""]);
    let html = scene.html();
    assert!(!html.contains(CARD), "{html}");
}

#[tokio::test]
async fn reopening_after_escape_shows_the_text_from_before() {
    let mut scene = one_note().await;
    scene.write("Cofre");
    scene.field_key(Key::Escape, Modifiers::empty());
    scene.click(PIN);
    let html = scene.html();
    assert!(html.contains("0 / 2.000"), "{html}");
}

#[tokio::test]
async fn ctrl_enter_keeps_the_text_and_closes() {
    let mut scene = one_note().await;
    scene.write("Cofre");
    scene.field_key(Key::Enter, Modifiers::CONTROL);
    assert_eq!(scene.texts(), ["Cofre"]);
    assert!(!scene.html().contains(CARD));
}

#[tokio::test]
async fn enter_alone_is_a_line_break_of_the_field() {
    let mut scene = one_note().await;
    scene.write("Cofre");
    scene.field_key(Key::Enter, Modifiers::empty());
    assert_eq!(scene.texts(), [""]);
    assert!(scene.html().contains(CARD));
}

#[tokio::test]
async fn the_close_button_keeps_the_text_and_closes() {
    let mut scene = one_note().await;
    scene.write("Cofre");
    scene.press_button("class", "text-button");
    assert_eq!(scene.texts(), ["Cofre"]);
    assert!(!scene.html().contains(CARD));
}

#[tokio::test]
async fn a_click_outside_with_select_keeps_the_text_and_closes() {
    let mut scene = one_note().await;
    scene.key("v");
    settle(&mut scene.dom).await;
    scene.click(PIN);
    scene.write("Cofre");
    scene.click(EMPTY);
    assert_eq!(scene.texts(), ["Cofre"]);
    assert!(!scene.html().contains(CARD));
}

#[tokio::test]
async fn a_click_outside_with_the_note_tool_keeps_the_text_and_opens_the_next_note() {
    let mut scene = one_note().await;
    scene.write("Cofre");
    scene.click(EMPTY);
    assert_eq!(scene.texts(), ["Cofre", ""]);
    assert!(scene.html().contains(">Nota 2<"));
}

#[tokio::test]
async fn pressing_another_pin_keeps_the_text_of_the_first() {
    let mut scene = one_note().await;
    scene.click(EMPTY);
    scene.click(PIN);
    scene.write("Cofre");
    scene.click(EMPTY);
    assert_eq!(scene.texts(), ["Cofre", ""]);
    assert!(scene.html().contains(">Nota 2<"));
}

// A troca de ferramenta chega por efeito: sem o blur, é ele que grava.
#[tokio::test]
async fn switching_the_tool_keeps_the_text() {
    let mut scene = scene().await;
    scene.click(PIN);
    settle(&mut scene.dom).await;
    scene.write("Cofre");
    scene.key("h");
    settle(&mut scene.dom).await;
    assert_eq!(scene.texts(), ["Cofre"]);
    assert!(!scene.html().contains(CARD));
}

#[tokio::test]
async fn switching_the_layer_keeps_the_text() {
    let mut scene = scene().await;
    scene.click(PIN);
    settle(&mut scene.dom).await;
    scene.write("Cofre");
    scene.press_button("title", "Chão");
    settle(&mut scene.dom).await;
    assert_eq!(scene.texts(), ["Cofre"]);
}

#[tokio::test]
async fn a_text_over_the_limit_warns_and_is_no_command() {
    let mut scene = one_note().await;
    scene.write(&"a".repeat(2134));
    scene.blur();
    let html = scene.html();
    let warning = "A nota passou de 2.000 caracteres. Corte 134 para guardar o texto.";
    assert!(html.contains(warning), "{html}");
    assert!(html.contains("2.134 / 2.000"), "{html}");
    assert!(html.contains("aria-invalid=\"true\""), "{html}");
    scene.undo();
    assert_eq!(scene.notes(), Vec::new(), "the only step is the creation");
}

#[tokio::test]
async fn a_text_over_the_limit_holds_the_card_against_a_click_outside() {
    let mut scene = one_note().await;
    scene.write(&"a".repeat(2134));
    scene.click(EMPTY);
    assert_eq!(scene.notes().len(), 1);
    assert!(scene.html().contains("Corte 134"));
    scene.press_button("class", "text-button");
    assert!(scene.html().contains("Corte 134"), "Fechar holds too");
}

#[tokio::test]
async fn escape_outside_the_field_drops_a_text_over_the_limit() {
    let mut scene = one_note().await;
    scene.write(&"a".repeat(2134));
    scene.key("Escape");
    assert!(!scene.html().contains(CARD));
    scene.click(PIN);
    let html = scene.html();
    assert!(html.contains("0 / 2.000"), "{html}");
}

#[tokio::test]
async fn picking_an_icon_is_one_step_and_ctrl_z_brings_the_icon_back() {
    let mut scene = one_note().await;
    scene.press_button("aria-label", "Perigo");
    assert_eq!(scene.notes()[0].icon, NoteIcon::Danger);
    scene.undo();
    assert_eq!(scene.notes()[0].icon, NoteIcon::Note);
}

#[tokio::test]
async fn picking_a_swatch_is_one_step() {
    let mut scene = one_note().await;
    scene.press_button("aria-label", "Vermelho");
    assert_eq!(scene.notes()[0].color.to_hex(), "#d9573b");
    scene.undo();
    assert_eq!(scene.notes()[0].color.to_hex(), "#d8b25a");
}

#[tokio::test]
async fn the_other_color_button_opens_the_picker_without_the_texture_tab() {
    let mut scene = one_note().await;
    scene.press_button("aria-label", "Outra cor");
    let html = scene.html();
    assert!(html.contains("color-popover__hex"), "{html}");
    assert!(!html.contains("Textura"), "{html}");
}

#[tokio::test]
async fn picking_an_icon_with_a_draft_saves_the_text_as_its_own_step() {
    let mut scene = one_note().await;
    scene.write("Cofre");
    scene.press_button("aria-label", "Perigo");
    assert_eq!(scene.texts(), ["Cofre"]);
    scene.undo();
    assert_eq!(scene.texts(), ["Cofre"]);
    assert_eq!(scene.notes()[0].icon, NoteIcon::Note);
}

#[tokio::test]
async fn delete_note_removes_it_without_asking_and_ctrl_z_brings_it_back() {
    let mut scene = one_note().await;
    let before = scene.notes();
    scene.press_button("class", "text-button text-button--destructive");
    assert_eq!(scene.notes(), Vec::new());
    assert!(!scene.html().contains(CARD));
    scene.undo();
    assert_eq!(scene.notes(), before);
}

#[tokio::test]
async fn undoing_the_note_away_closes_the_card_without_a_command() {
    let mut scene = one_note().await;
    scene.undo();
    assert_eq!(scene.notes(), Vec::new());
    assert!(!scene.html().contains(CARD));
    let newer = press(&mut scene.dom, scene.frame, "y", Modifiers::CONTROL);
    scene.keep(newer);
    assert_eq!(scene.texts(), [""], "redo survived: nothing ran in between");
}

#[tokio::test]
async fn keys_typed_in_the_field_do_not_reach_the_editor() {
    let keys = [
        (Key::Delete, Modifiers::empty()),
        (Key::Backspace, Modifiers::empty()),
        (Key::Character("z".to_owned()), Modifiers::CONTROL),
        (Key::Character("v".to_owned()), Modifiers::empty()),
        (Key::Character("h".to_owned()), Modifiers::empty()),
    ];
    for (key, modifiers) in keys {
        let mut scene = one_note().await;
        scene.field_key(key.clone(), modifiers);
        assert_eq!(scene.notes().len(), 1, "{key:?}");
        let html = scene.html();
        assert!(html.contains(CARD), "{key:?}: {html}");
        assert!(html.contains("Arraste para mover"), "{key:?}: {html}");
    }
}

#[tokio::test]
async fn a_press_on_the_card_does_not_reach_the_map() {
    let mut scene = one_note().await;
    let card = scene.element("aria-label", "Nota 1");
    let newer = pointer(&mut scene.dom, card, Hand::LEFT, ("mousedown", EMPTY));
    scene.keep(newer);
    assert_eq!(scene.notes().len(), 1);
}

#[tokio::test]
async fn the_card_is_away_while_the_pin_is_held_and_comes_back_on_release() {
    let mut scene = one_note().await;
    scene.mouse_at("mousedown", PIN);
    scene.mouse_at("mousemove", (350.0, 210.0));
    assert!(!scene.html().contains(CARD));
    scene.mouse_at("mouseup", (350.0, 210.0));
    assert!(scene.html().contains(CARD));
}

// Regression: o viewport lê as coordenadas do elemento; as do cartão
// moveriam o cursor do rodapé e o pan (achado na revisão da fase, 2026-12-16).
#[tokio::test]
async fn a_move_over_the_card_does_not_move_the_map_cursor() {
    let mut scene = one_note().await;
    scene.mouse_at("mousemove", EMPTY);
    let before = scene.html();
    let card = scene.element("aria-label", "Nota 1");
    pointer(
        &mut scene.dom,
        card,
        Hand::LEFT,
        ("mousemove", (10.0, 10.0)),
    );
    assert_eq!(scene.html(), before);
}
