//! A iluminação na moldura: a seção vira comando do histórico e o "+" cria a
//! camada de Iluminação.

use std::sync::Arc;

use dioxus::html::{Modifiers, PlatformEventData, SerializedHtmlEventConverter};
use dioxus::prelude::*;

use super::map_editing::{frame_after, press};
use crate::routes::library::fixtures::dom_events::{Listeners, mount, mouse, press_with, rerender};
use crate::services::IdSource;
use crate::test_support::SequentialIdSource;

const OFF_NOTE: &str = "Desligada: o mapa aparece sem luz nem sombra.";

/// O `change` de um controle (a caixa, ou o range ao soltar).
fn change(dom: &mut VirtualDom, target: dioxus::core::ElementId, value: &str) -> Listeners {
    dioxus::html::set_event_converter(Box::new(SerializedHtmlEventConverter));
    let data = dioxus::html::SerializedFormData::new(value.to_owned(), Vec::new());
    let event = PlatformEventData::new(Box::new(data));
    dom.runtime()
        .handle_event("change", Event::new(std::rc::Rc::new(event), true), target);
    rerender(dom)
}

fn undo(dom: &mut VirtualDom, listeners: &Listeners) -> String {
    press(dom, listeners.of("keydown")[0], "z", Modifiers::CONTROL);
    dioxus_ssr::render(dom)
}

#[test]
fn the_section_sits_below_layers_turned_off() {
    let mut dom = frame_after(Vec::new());
    mount(&mut dom);
    let html = dioxus_ssr::render(&dom);
    let layers = html.find("<span>Camadas</span>").expect("layers");
    let lighting = html
        .find("<span>Iluminação do mapa</span>")
        .expect("lighting");
    assert!(layers < lighting, "{html}");
    assert!(html.contains(OFF_NOTE), "{html}");
}

#[test]
fn turning_on_and_dragging_darkness_are_one_undo_step_each() {
    let mut dom = frame_after(Vec::new());
    let listeners = mount(&mut dom);
    let checkbox = listeners.of("change")[0];
    let shown = change(&mut dom, checkbox, "true");
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("70 %") && !html.contains(OFF_NOTE), "{html}");

    let slider = shown.with_attr("aria-label", "Escuridão");
    change(&mut dom, slider, "30");
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("30 %"), "{html}");

    let html = undo(&mut dom, &listeners);
    assert!(html.contains("70 %"), "{html}");
    let html = undo(&mut dom, &listeners);
    assert!(html.contains(OFF_NOTE), "{html}");
}

#[test]
fn the_plus_of_layers_creates_iluminacao_2_and_ctrl_z_takes_it_out() {
    let mut dom = frame_after(Vec::new());
    let ids: Arc<dyn IdSource> = Arc::new(SequentialIdSource::default());
    dom.provide_root_context(ids);
    let listeners = mount(&mut dom);
    mouse(
        &dom,
        "click",
        listeners.with_attr("aria-label", "Nova camada"),
    );
    let menu = rerender(&mut dom).with_attr("aria-label", "Tipo da nova camada");
    for _ in 0..3 {
        press_with(&dom, menu, Key::ArrowDown, Modifiers::empty());
    }
    press_with(&dom, menu, Key::Enter, Modifiers::empty());
    dom.render_immediate_to_vec();
    let html = dioxus_ssr::render(&dom);
    let row = html
        .split("<li ")
        .find(|piece| piece.contains("title=\"Iluminação 2\""))
        .expect("the new row");
    assert!(row.contains(">Iluminação</span>"), "{html}");

    let html = undo(&mut dom, &listeners);
    assert!(!html.contains("Iluminação 2"), "{html}");
}
