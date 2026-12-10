//! A ferramenta Luz na moldura: o clique numa camada de Iluminação vira um
//! `AddLights` com o estilo da barra "Próxima luz".

use std::rc::Rc;

use daidalos_core::document::{LayerId, PointLight};
use dioxus::core::ElementId;
use dioxus::html::{
    Modifiers, PlatformEventData, SerializedFormData, SerializedHtmlEventConverter,
    set_event_converter,
};
use dioxus::prelude::*;

use super::drawing::{Hand, Snapshot, click, pan_one_cell, point, pointer, watched_frame};
use super::map_editing::press;
use crate::routes::library::fixtures::dom_events::{Listeners, mouse, rerender, type_text};

struct Scene {
    dom: VirtualDom,
    frame: ElementId,
    viewport: ElementId,
    snapshot: Snapshot,
    /// Os ouvintes da moldura e os que a barra criou.
    listeners: Listeners,
}

/// A moldura com a origem do mundo em (−1, −1) da tela, com `layer` ativa e
/// a tecla I apertada.
fn scene_on(layer: &str) -> Scene {
    let (mut dom, listeners, snapshot) = watched_frame();
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    let frame = listeners.of("keydown")[0];
    pan_one_cell(&mut dom, viewport);
    mouse(&dom, "click", listeners.with_attr("title", layer));
    rerender(&mut dom);
    let listeners = press(&mut dom, frame, "i", Modifiers::empty());
    Scene {
        dom,
        frame,
        viewport,
        snapshot,
        listeners,
    }
}

fn scene() -> Scene {
    scene_on("Iluminação")
}

impl Scene {
    fn click(&mut self, at: (f64, f64)) {
        click(&mut self.dom, self.viewport, at);
    }

    fn lights(&self) -> Vec<PointLight> {
        let document = self.snapshot.document();
        let layer = document.layer(LayerId::FOURTH).expect("the lighting layer");
        layer.lights().to_vec()
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    /// Arrasta o controle `label` da barra até `value` e solta.
    fn slide(&mut self, label: &str, value: &str) {
        let slider = self.listeners.with_attr("aria-label", label);
        type_text(&self.dom, slider, value);
        release_slider(&mut self.dom, slider, value);
    }
}

/// O `change` de soltar um controle em `value`.
pub(super) fn release_slider(dom: &mut VirtualDom, slider: ElementId, value: &str) {
    set_event_converter(Box::new(SerializedHtmlEventConverter));
    let data = SerializedFormData::new(value.to_owned(), Vec::new());
    let event = PlatformEventData::new(Box::new(data));
    dom.runtime()
        .handle_event("change", Event::new(Rc::new(event), true), slider);
    rerender(dom);
}

fn tool_button(html: &str) -> &str {
    html.split("<button")
        .find(|piece| piece.contains("aria-label=\"Luz (I)\""))
        .expect("the light button is in the bar")
}

#[test]
fn i_picks_the_tool_with_its_bar_and_hint() {
    let html = scene().html();
    assert!(
        tool_button(&html).contains("aria-pressed=\"true\""),
        "{html}"
    );
    assert!(html.contains("Próxima luz"), "{html}");
    assert!(html.contains("Clique para pôr a luz"), "{html}");
}

#[test]
fn one_click_adds_one_default_light_at_the_snapped_point_and_one_ctrl_z_takes_it() {
    let mut scene = scene();
    scene.click((220.0, 210.0));
    let lights = scene.lights();
    assert_eq!(lights.len(), 1, "{lights:?}");
    assert_eq!(lights[0].position, point(2.0, 2.0));
    assert!((lights[0].source.radius.get() - 4.0).abs() < f32::EPSILON);
    press(&mut scene.dom, scene.frame, "z", Modifiers::CONTROL);
    assert_eq!(scene.lights(), Vec::new());
}

#[test]
fn alt_places_the_light_off_the_snap() {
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
    let lights = scene.lights();
    assert_eq!(lights[0].position, point(2.5, 2.0));
}

#[test]
fn the_radius_chosen_on_the_bar_goes_into_the_next_light() {
    let mut scene = scene();
    scene.slide("Raio", "8.5");
    scene.slide("Intensidade", "40");
    scene.click((210.0, 210.0));
    let source = scene.lights()[0].source;
    assert!((source.radius.get() - 8.5).abs() < f32::EPSILON);
    assert!((source.intensity.get() - 0.4).abs() < f32::EPSILON);
}

#[test]
fn hovering_previews_the_radius_circle_without_touching_the_map() {
    let mut scene = scene();
    pointer(
        &mut scene.dom,
        scene.viewport,
        Hand::LEFT,
        ("mousemove", (210.0, 210.0)),
    );
    let html = scene.html();
    assert!(
        html.contains("class=\"draft-light-radius\" cx=\"210\" cy=\"210\" r=\"280\""),
        "{html}"
    );
    assert_eq!(scene.lights(), Vec::new());
}

#[test]
fn outside_a_lighting_layer_the_tool_is_disabled_and_says_why() {
    let mut scene = scene_on("Chão");
    let html = scene.html();
    assert!(tool_button(&html).contains(" disabled"), "{html}");
    assert!(
        html.contains("Luzes e áreas de luz só vão numa camada de iluminação."),
        "{html}"
    );
    assert!(!html.contains("Próxima luz"), "{html}");
    scene.click((210.0, 210.0));
    assert_eq!(scene.lights(), Vec::new());
}

#[test]
fn a_locked_or_hidden_lighting_layer_disables_the_tool_and_says_why() {
    const CASES: [(&str, &str); 2] = [
        ("Travar “Iluminação”", "A camada “Iluminação” está travada"),
        ("Ocultar “Iluminação”", "A camada “Iluminação” está oculta"),
    ];
    for (action, reason) in CASES {
        let (mut dom, listeners, snapshot) = watched_frame();
        let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
        let frame = listeners.of("keydown")[0];
        mouse(&dom, "click", listeners.with_attr("title", "Iluminação"));
        mouse(&dom, "click", listeners.with_attr("aria-label", action));
        rerender(&mut dom);
        press(&mut dom, frame, "i", Modifiers::empty());
        click(&mut dom, viewport, (210.0, 210.0));
        let html = dioxus_ssr::render(&dom);
        assert!(tool_button(&html).contains(" disabled"), "{action}: {html}");
        assert!(html.contains(reason), "{action}: {html}");
        let document = snapshot.document();
        let layer = document.layer(LayerId::FOURTH).expect("the lighting layer");
        assert!(layer.lights().is_empty(), "{action}");
    }
}

#[test]
fn the_placed_light_gets_a_marker_even_with_the_lighting_off() {
    let mut scene = scene();
    scene.click((210.0, 210.0));
    let html = scene.html();
    assert!(
        html.contains("class=\"light-marker\" cx=\"210\" cy=\"210\""),
        "{html}"
    );
    assert!(!html.contains("class=\"lighting\""), "{html}");
}
