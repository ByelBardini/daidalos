//! Girar a textura de uma forma escolhida, pela moldura do editor.
use daidalos_core::document::Paint;
use dioxus::core::ElementId;
use dioxus::html::{Modifiers, PlatformEventData, SerializedFormData};
use dioxus::prelude::*;
use std::rc::Rc;

use super::drawing::{Hand, Snapshot, click, drag, pan_one_cell, watched_frame};
use super::map_editing::press;
use crate::routes::library::fixtures::dom_events::{mouse, rerender};

fn degrees(snapshot: &Snapshot) -> Vec<f32> {
    snapshot
        .shapes()
        .iter()
        .filter_map(|shape| match shape.fill() {
            Some(Paint::Texture { rotation, .. }) => Some(rotation.degrees()),
            _ => None,
        })
        .collect()
}

fn release_slider(dom: &mut VirtualDom, target: ElementId, value: &str) {
    let data = SerializedFormData::new(value.to_owned(), Vec::new());
    let event = PlatformEventData::new(Box::new(data));
    dom.runtime()
        .handle_event("change", Event::new(Rc::new(event), true), target);
    rerender(dom);
}

#[test]
fn turning_the_texture_of_the_selection_is_one_undo_step() {
    let (mut dom, listeners, snapshot) = watched_frame();
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    let frame = listeners.of("keydown")[0];
    pan_one_cell(&mut dom, viewport);
    press(&mut dom, frame, "r", Modifiers::empty());
    drag(
        &mut dom,
        viewport,
        Hand::LEFT,
        [(140.0, 140.0), (700.0, 560.0)],
    );
    press(&mut dom, frame, "v", Modifiers::empty());
    let bar = click(&mut dom, viewport, (420.0, 350.0));
    let swatch = bar.with_attr("aria-label", "Cor do preenchimento: #8a8273");
    mouse(&dom, "click", swatch);
    let popover = rerender(&mut dom);
    mouse(&dom, "click", popover.with_attr("aria-selected", "false"));
    let tab = rerender(&mut dom);
    mouse(&dom, "click", tab.with_attr("aria-label", "Pedra lisa"));
    let textured = rerender(&mut dom);
    assert_eq!(degrees(&snapshot), [0.0]);

    let rotation = textured.with_attr("aria-label", "Rotação");
    release_slider(&mut dom, rotation, "90");
    assert_eq!(degrees(&snapshot), [90.0]);

    press(&mut dom, frame, "z", Modifiers::CONTROL);
    assert_eq!(degrees(&snapshot), [0.0], "still textured, turned back");
}
