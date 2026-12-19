//! A linha "Tinta" na moldura: tingir os selecionados num passo e o próximo
//! objeto.

use daidalos_core::document::{Color, LayerId, PlacedObject, Tint};
use dioxus::core::ElementId;
use dioxus::html::Modifiers;
use dioxus::prelude::*;

use super::drawing::{Hand, Snapshot, click, pan_one_cell, pointer, watched_frame};
use super::map_editing::press;
use crate::editor::object_selection::TintEdit;
use crate::routes::library::fixtures::dom_events::{Listeners, mouse, rerender, type_text};

const BLUE: Color = Color::rgb(0x4a, 0x7f, 0xd0);

struct Scene {
    dom: VirtualDom,
    frame: ElementId,
    viewport: ElementId,
    snapshot: Snapshot,
    /// Os ouvintes da barra "Próximo objeto".
    bar: Option<Listeners>,
}

/// A ferramenta Objeto com o Barril escolhido.
fn barrel_tool() -> Scene {
    let (mut dom, listeners, snapshot) = watched_frame();
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    let frame = listeners.of("keydown")[0];
    pan_one_cell(&mut dom, viewport);
    mouse(&dom, "click", listeners.with_attr("title", "Objetos"));
    rerender(&mut dom);
    let tool = press(&mut dom, frame, "o", Modifiers::empty());
    mouse(&dom, "click", tool.with_attr("title", "Barril"));
    rerender(&mut dom);
    Scene {
        dom,
        frame,
        viewport,
        snapshot,
        bar: Some(tool),
    }
}

impl Scene {
    fn tints(&self) -> Vec<Option<Tint>> {
        let document = self.snapshot.document();
        let layer = document.layer(LayerId::THIRD).expect("the objects layer");
        layer
            .objects()
            .iter()
            .map(|object: &PlacedObject| object.tint)
            .collect()
    }

    /// Abre a amostra e digita a cor.
    fn pick_blue(&mut self, bar: &Listeners) {
        mouse(
            &self.dom,
            "click",
            bar.with_attr("aria-label", "Cor da tinta"),
        );
        let popover = rerender(&mut self.dom);
        type_text(
            &self.dom,
            popover.with_attr("aria-label", "Cor em hexadecimal"),
            "#4a7fd0",
        );
        rerender(&mut self.dom);
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }
}

fn blue_at_sixty() -> Option<Tint> {
    TintEdit::Color(BLUE).applied(None)
}

#[test]
fn picking_a_color_tints_the_selection_in_one_undo_step() {
    let mut scene = barrel_tool();
    click(&mut scene.dom, scene.viewport, (210.0, 210.0));
    click(&mut scene.dom, scene.viewport, (490.0, 210.0));
    press(&mut scene.dom, scene.frame, "v", Modifiers::empty());
    let [from, to] = [(35.0, 35.0), (560.0, 280.0)];
    let gesture = [("mousedown", from), ("mousemove", to)];
    for step in gesture {
        pointer(&mut scene.dom, scene.viewport, Hand::LEFT, step);
    }
    // A barra nasce ao soltar: os ouvintes dela vêm deste evento.
    let release = ("mouseup", to);
    let selected = pointer(&mut scene.dom, scene.viewport, Hand::LEFT, release);
    scene.pick_blue(&selected);
    assert_eq!(scene.tints(), vec![blue_at_sixty(); 2]);
    assert!(scene.html().contains("Tirar tinta"));

    press(&mut scene.dom, scene.frame, "z", Modifiers::CONTROL);
    assert_eq!(scene.tints(), vec![None; 2]);
}

#[test]
fn the_next_object_is_born_tinted_and_previews_it() {
    let mut scene = barrel_tool();
    let bar = scene.bar.take().expect("the tool bar");
    scene.pick_blue(&bar);
    pointer(
        &mut scene.dom,
        scene.viewport,
        Hand::LEFT,
        ("mousemove", (210.0, 210.0)),
    );
    assert!(
        scene.html().contains("draft-tint-4a7fd0"),
        "{}",
        scene.html()
    );

    click(&mut scene.dom, scene.viewport, (210.0, 210.0));
    click(&mut scene.dom, scene.viewport, (490.0, 210.0));
    assert_eq!(scene.tints(), vec![blue_at_sixty(); 2]);
}
