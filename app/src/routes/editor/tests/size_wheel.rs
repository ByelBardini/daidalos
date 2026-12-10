//! Shift+roda nas ferramentas com tamanho: o valor da barra muda e o zoom não.

use std::rc::Rc;

use dioxus::core::ElementId;
use dioxus::html::geometry::{ClientPoint, Coordinates, ElementPoint, PagePoint, ScreenPoint};
use dioxus::html::input_data::{MouseButton, MouseButtonSet};
use dioxus::html::point_interaction::SerializedPointInteraction;
use dioxus::html::{
    Modifiers, PlatformEventData, SerializedHtmlEventConverter, SerializedWheelData,
    set_event_converter,
};
use dioxus::prelude::*;

use super::drawing::watched_frame;
use super::map_editing::press;
use crate::routes::library::fixtures::dom_events::{Listeners, mouse, rerender};

/// A roda no meio do viewport. Com Shift o webview entrega o giro no eixo
/// horizontal.
pub(super) fn spin(dom: &mut VirtualDom, viewport: ElementId, (x, y): (f64, f64), keys: Modifiers) {
    set_event_converter(Box::new(SerializedHtmlEventConverter));
    let at = Coordinates::new(
        ScreenPoint::new(210.0, 210.0),
        ClientPoint::new(210.0, 210.0),
        ElementPoint::new(210.0, 210.0),
        PagePoint::new(210.0, 210.0),
    );
    let data = SerializedWheelData {
        mouse: SerializedPointInteraction::new(
            Some(MouseButton::Primary),
            MouseButtonSet::default(),
            at,
            keys,
        ),
        delta_mode: 0,
        delta_x: x,
        delta_y: y,
        delta_z: 0.0,
    };
    let event = PlatformEventData::new(Box::new(data));
    dom.runtime()
        .handle_event("wheel", Event::new(Rc::new(event), true), viewport);
    rerender(dom);
}

const UP: (f64, f64) = (-100.0, 0.0);
const DOWN: (f64, f64) = (100.0, 0.0);
const SAME_ZOOM: &str = "<span class=\"status-bar__zoom-value\">100 %</span>";

struct Scene {
    dom: VirtualDom,
    viewport: ElementId,
    /// Os ouvintes que a barra da ferramenta criou.
    bar: Listeners,
}

/// A moldura com a camada `layer` ativa (sem ela, a de Chão) e a tecla da
/// ferramenta apertada.
fn scene(layer: Option<&str>, key: &str) -> Scene {
    let (mut dom, listeners, _) = watched_frame();
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    let frame = listeners.of("keydown")[0];
    if let Some(layer) = layer {
        mouse(&dom, "click", listeners.with_attr("title", layer));
        rerender(&mut dom);
    }
    let bar = press(&mut dom, frame, key, Modifiers::empty());
    Scene { dom, viewport, bar }
}

impl Scene {
    /// A tela depois de um passo da roda com Shift.
    fn turned(&mut self, delta: (f64, f64)) -> String {
        spin(&mut self.dom, self.viewport, delta, Modifiers::SHIFT);
        dioxus_ssr::render(&self.dom)
    }
}

fn assert_value(html: &str, label: &str, value: &str) {
    let field = format!("aria-label=\"{label}: valor\" value=\"{value}\"");
    assert!(html.contains(&field), "{field}: {html}");
    assert!(html.contains(SAME_ZOOM), "{html}");
}

#[test]
fn brush_and_eraser_change_their_width() {
    for key in ["b", "e"] {
        let mut scene = scene(None, key);
        assert_value(&scene.turned(UP), "Largura", "2,5");
        scene.turned(DOWN);
        assert_value(&scene.turned(DOWN), "Largura", "1,75");
    }
}

#[test]
fn the_cell_tool_changes_its_square() {
    let mut scene = scene(None, "c");
    let html = scene.turned(UP);
    let two = html
        .split("<button")
        .find(|piece| piece.contains("data-option=\"cell-2\""))
        .expect("the size is offered");
    assert!(two.contains("aria-checked=\"true\""), "{html}");
    assert!(html.contains(SAME_ZOOM), "{html}");
}

#[test]
fn scatter_and_light_change_their_radius() {
    let mut scatter = scene(Some("Objetos"), "s");
    assert_value(&scatter.turned(UP), "Raio", "2");
    let mut lamp = scene(Some("Iluminação"), "i");
    assert_value(&lamp.turned(UP), "Raio", "4,5");
    lamp.turned(DOWN);
    assert_value(&lamp.turned(DOWN), "Raio", "3,5");
}

#[test]
fn a_light_area_changes_the_radius_of_its_light() {
    let mut scene = scene(Some("Iluminação"), "a");
    mouse(
        &scene.dom,
        "click",
        scene.bar.with_attr("aria-label", "Luz"),
    );
    rerender(&mut scene.dom);
    assert_value(&scene.turned(UP), "Raio", "4,5");
}

#[test]
fn without_shift_the_wheel_still_zooms_with_a_sized_tool() {
    let mut scene = scene(None, "b");
    spin(
        &mut scene.dom,
        scene.viewport,
        (0.0, -100.0),
        Modifiers::empty(),
    );
    let html = dioxus_ssr::render(&scene.dom);
    assert!(!html.contains(SAME_ZOOM), "{html}");
    assert!(
        html.contains("aria-label=\"Largura: valor\" value=\"2\""),
        "{html}"
    );
}
