//! A ferramenta Área de luz na moldura: o traço numa camada de Iluminação vira
//! um `AddAreas` com a forma e o efeito da barra "Próxima área".

use std::rc::Rc;

use daidalos_core::document::{
    Ambient, AreaEffect, Color, Darkness, LayerId, LightArea, LightingSettings,
};
use daidalos_core::geometry::{ShapeView, WorldRect};
use dioxus::core::ElementId;
use dioxus::html::{
    Modifiers, PlatformEventData, SerializedFormData, SerializedHtmlEventConverter,
    set_event_converter,
};
use dioxus::prelude::*;

use super::drawing::{Hand, Snapshot, click, drag, pan_one_cell, point, pointer, watched_frame};
use super::map_editing::press;
use crate::routes::library::fixtures::dom_events::{Listeners, mouse, rerender, type_text};

struct Scene {
    dom: VirtualDom,
    frame: ElementId,
    viewport: ElementId,
    snapshot: Snapshot,
    /// Os ouvintes que a barra criou.
    listeners: Listeners,
}

/// A moldura com a origem do mundo em (−1, −1) da tela, com `layer` ativa e
/// a tecla A apertada.
fn scene_on(layer: &str) -> Scene {
    let (mut dom, listeners, snapshot) = watched_frame();
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    let frame = listeners.of("keydown")[0];
    pan_one_cell(&mut dom, viewport);
    mouse(&dom, "click", listeners.with_attr("title", layer));
    rerender(&mut dom);
    let listeners = press(&mut dom, frame, "a", Modifiers::empty());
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

fn rect(min: (f32, f32), max: (f32, f32)) -> WorldRect {
    WorldRect::from_corners(point(min.0, min.1), point(max.0, max.1))
}

impl Scene {
    /// Arrasta de (1, 1) a (3, 2) no mundo.
    fn drag_room(&mut self) {
        let corners = [(140.0, 140.0), (280.0, 210.0)];
        drag(&mut self.dom, self.viewport, Hand::LEFT, corners);
    }

    fn click(&mut self, at: (f64, f64)) {
        click(&mut self.dom, self.viewport, at);
    }

    fn key(&mut self, key: &str, modifiers: Modifiers) {
        press(&mut self.dom, self.frame, key, modifiers);
    }

    fn areas(&self) -> Vec<LightArea> {
        let document = self.snapshot.document();
        let layer = document.layer(LayerId::FOURTH).expect("the lighting layer");
        layer.areas().to_vec()
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    /// Escolhe a opção `label` de um grupo da barra.
    fn choose(&mut self, label: &str) {
        let option = self.listeners.with_attr("aria-label", label);
        mouse(&self.dom, "click", option);
        rerender(&mut self.dom);
    }

    /// Arrasta o controle `label` da barra até `value` e solta.
    fn slide(&mut self, label: &str, value: &str) {
        let slider = self.listeners.with_attr("aria-label", label);
        type_text(&self.dom, slider, value);
        set_event_converter(Box::new(SerializedHtmlEventConverter));
        let data = SerializedFormData::new(value.to_owned(), Vec::new());
        let event = PlatformEventData::new(Box::new(data));
        self.dom
            .runtime()
            .handle_event("change", Event::new(Rc::new(event), true), slider);
        rerender(&mut self.dom);
    }
}

fn tool_button(html: &str) -> &str {
    html.split("<button")
        .find(|piece| piece.contains("aria-label=\"Área de luz (A)\""))
        .expect("the area button is in the bar")
}

#[test]
fn a_picks_the_tool_with_its_bar_and_hint() {
    let html = scene().html();
    assert!(
        tool_button(&html).contains("aria-pressed=\"true\""),
        "{html}"
    );
    for present in [
        "Próxima área",
        "Retângulo",
        "Elipse",
        "Polígono",
        "Ambiente",
        "Escuridão mágica",
        "Cor da área: #ffffff",
        r#"aria-label="Escuridão: valor" value="0""#,
        "Arraste para desenhar a área",
    ] {
        assert!(html.contains(present), "{present}: {html}");
    }
}

#[test]
fn one_drag_adds_one_ambient_rectangle_and_one_ctrl_z_takes_it() {
    let mut scene = scene();
    scene.drag_room();
    let areas = scene.areas();
    assert_eq!(areas.len(), 1, "{areas:?}");
    assert_eq!(
        areas[0].geometry.view(),
        ShapeView::Rect(rect((1.0, 1.0), (3.0, 2.0)))
    );
    let daylight = Ambient {
        color: Color::rgb(0xff, 0xff, 0xff),
        darkness: Darkness::new(0.0).expect("in range"),
    };
    assert_eq!(areas[0].effect, AreaEffect::Ambient(daylight));
    assert_eq!(scene.snapshot.shapes(), Vec::new());
    scene.key("z", Modifiers::CONTROL);
    assert_eq!(scene.areas(), Vec::new());
}

#[test]
fn the_ellipse_of_the_bar_draws_an_ellipse() {
    let mut scene = scene();
    scene.choose("Elipse");
    scene.drag_room();
    let areas = scene.areas();
    assert!(
        matches!(areas[0].geometry.view(), ShapeView::Ellipse { .. }),
        "{areas:?}"
    );
}

#[test]
fn the_polygon_of_the_bar_closes_with_enter() {
    let mut scene = scene();
    scene.choose("Polígono");
    assert!(
        scene.html().contains("Clique ponto a ponto"),
        "{}",
        scene.html()
    );
    for at in [(140.0, 140.0), (280.0, 140.0), (280.0, 280.0)] {
        scene.click(at);
    }
    assert_eq!(scene.areas(), Vec::new());
    scene.key("Enter", Modifiers::empty());
    let areas = scene.areas();
    assert!(
        matches!(areas[0].geometry.view(), ShapeView::Polygon(points) if points.len() == 3),
        "{areas:?}"
    );
}

#[test]
fn changing_the_shape_gives_up_the_polygon_being_drawn() {
    let mut scene = scene();
    scene.choose("Polígono");
    scene.click((140.0, 140.0));
    scene.click((280.0, 140.0));
    scene.choose("Retângulo");
    assert!(!scene.html().contains("draft-vertex"), "{}", scene.html());
}

#[test]
fn escape_and_a_drag_without_area_create_nothing() {
    let mut scene = scene();
    pointer(
        &mut scene.dom,
        scene.viewport,
        Hand::LEFT,
        ("mousedown", (140.0, 140.0)),
    );
    pointer(
        &mut scene.dom,
        scene.viewport,
        Hand::LEFT,
        ("mousemove", (280.0, 210.0)),
    );
    assert!(scene.html().contains("draft-shape"), "{}", scene.html());
    scene.key("Escape", Modifiers::empty());
    pointer(
        &mut scene.dom,
        scene.viewport,
        Hand::LEFT,
        ("mouseup", (280.0, 210.0)),
    );
    scene.click((140.0, 140.0));
    assert_eq!(scene.areas(), Vec::new());
}

#[test]
fn magic_darkness_hides_darkness_and_color_and_draws_it() {
    let mut scene = scene();
    scene.choose("Escuridão mágica");
    let html = scene.html();
    for absent in ["Cor da área", "aria-label=\"Escuridão\""] {
        assert!(!html.contains(absent), "{absent}: {html}");
    }
    scene.drag_room();
    assert_eq!(scene.areas()[0].effect, AreaEffect::MagicDarkness);
}

#[test]
fn the_darkness_of_the_bar_goes_into_the_next_area() {
    let mut scene = scene();
    scene.slide("Escuridão", "45");
    scene.drag_room();
    let expected = Ambient {
        color: Color::rgb(0xff, 0xff, 0xff),
        darkness: Darkness::new(0.45).expect("in range"),
    };
    assert_eq!(scene.areas()[0].effect, AreaEffect::Ambient(expected));
}

#[test]
fn a_placed_area_gets_a_dashed_outline_even_with_the_lighting_off() {
    let mut scene = scene();
    assert!(!scene.html().contains("area-outline"), "{}", scene.html());
    scene.drag_room();
    let document = scene.snapshot.document();
    assert_eq!(document.lighting(), LightingSettings::default());
    let html = scene.html();
    assert!(
        html.contains("class=\"area-outline\" x=\"140\" y=\"140\" width=\"140\" height=\"70\""),
        "{html}"
    );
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
    assert!(!html.contains("Próxima área"), "{html}");
    scene.drag_room();
    assert_eq!(scene.areas(), Vec::new());
}

#[test]
fn a_locked_or_hidden_lighting_layer_disables_the_tool() {
    for action in ["Travar “Iluminação”", "Ocultar “Iluminação”"] {
        let (mut dom, listeners, snapshot) = watched_frame();
        let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
        let frame = listeners.of("keydown")[0];
        mouse(&dom, "click", listeners.with_attr("title", "Iluminação"));
        mouse(&dom, "click", listeners.with_attr("aria-label", action));
        rerender(&mut dom);
        press(&mut dom, frame, "a", Modifiers::empty());
        drag(&mut dom, viewport, Hand::LEFT, [(0.0, 0.0), (140.0, 140.0)]);
        let html = dioxus_ssr::render(&dom);
        assert!(tool_button(&html).contains(" disabled"), "{action}: {html}");
        let document = snapshot.document();
        let layer = document.layer(LayerId::FOURTH).expect("the lighting layer");
        assert!(layer.areas().is_empty(), "{action}");
    }
}

#[test]
fn back_on_the_floor_the_rectangle_draws_a_shape_and_no_area() {
    let (mut dom, listeners, snapshot) = watched_frame();
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    let frame = listeners.of("keydown")[0];
    mouse(&dom, "click", listeners.with_attr("title", "Iluminação"));
    rerender(&mut dom);
    press(&mut dom, frame, "a", Modifiers::empty());
    mouse(&dom, "click", listeners.with_attr("title", "Chão"));
    rerender(&mut dom);
    press(&mut dom, frame, "r", Modifiers::empty());
    drag(
        &mut dom,
        viewport,
        Hand::LEFT,
        [(70.0, 70.0), (210.0, 140.0)],
    );
    assert_eq!(snapshot.shapes().len(), 1);
    let document = snapshot.document();
    let layer = document.layer(LayerId::FOURTH).expect("the lighting layer");
    assert_eq!(layer.areas(), []);
}
