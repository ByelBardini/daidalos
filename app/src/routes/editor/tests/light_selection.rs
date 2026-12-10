//! A Selecionar numa camada de Iluminação: pegar, mover, redimensionar,
//! duplicar, apagar e editar luzes e áreas, um Ctrl+Z por gesto.

use daidalos_core::document::{AreaEffect, LayerId, LightArea, PointLight};
use daidalos_core::geometry::WorldRect;
use dioxus::core::ElementId;
use dioxus::html::{Modifiers, SerializedHtmlEventConverter, set_event_converter};
use dioxus::prelude::*;

use super::drawing::{Hand, Snapshot, click, drag, pan_one_cell, point, pointer, watched_frame};
use super::map_editing::press;
use crate::routes::library::fixtures::dom_events::{Listeners, mouse, rerender, type_text};

struct Scene {
    dom: VirtualDom,
    frame: ElementId,
    viewport: ElementId,
    snapshot: Snapshot,
}

/// A origem do mundo em (−1, −1) da tela, a camada de Iluminação ativa, duas
/// luzes em (2, 2) e (8, 2), uma área de (1, 4) a (3, 6) e a Selecionar.
fn lit_room() -> Scene {
    let (mut dom, listeners, snapshot) = watched_frame();
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    let frame = listeners.of("keydown")[0];
    pan_one_cell(&mut dom, viewport);
    mouse(&dom, "click", listeners.with_attr("title", "Iluminação"));
    rerender(&mut dom);
    press(&mut dom, frame, "i", Modifiers::empty());
    click(&mut dom, viewport, (210.0, 210.0));
    click(&mut dom, viewport, (630.0, 210.0));
    press(&mut dom, frame, "a", Modifiers::empty());
    drag(
        &mut dom,
        viewport,
        Hand::LEFT,
        [(140.0, 350.0), (280.0, 490.0)],
    );
    press(&mut dom, frame, "v", Modifiers::empty());
    Scene {
        dom,
        frame,
        viewport,
        snapshot,
    }
}

const FIRST_LIGHT: (f64, f64) = (210.0, 210.0);
const SECOND_LIGHT: (f64, f64) = (630.0, 210.0);
const AREA: (f64, f64) = (210.0, 420.0);

fn rect(min: (f32, f32), max: (f32, f32)) -> WorldRect {
    WorldRect::from_corners(point(min.0, min.1), point(max.0, max.1))
}

impl Scene {
    fn lights(&self) -> Vec<PointLight> {
        let document = self.snapshot.document();
        let layer = document.layer(LayerId::FOURTH).expect("the lighting layer");
        layer.lights().to_vec()
    }

    fn areas(&self) -> Vec<LightArea> {
        let document = self.snapshot.document();
        let layer = document.layer(LayerId::FOURTH).expect("the lighting layer");
        layer.areas().to_vec()
    }

    fn click(&mut self, at: (f64, f64)) -> Listeners {
        click(&mut self.dom, self.viewport, at)
    }

    fn shift_click(&mut self, at: (f64, f64)) {
        let shift = Hand {
            modifiers: Modifiers::SHIFT,
            ..Hand::LEFT
        };
        pointer(&mut self.dom, self.viewport, shift, ("mousedown", at));
        pointer(&mut self.dom, self.viewport, shift, ("mouseup", at));
    }

    fn mouse_at(&mut self, name: &str, at: (f64, f64)) {
        pointer(&mut self.dom, self.viewport, Hand::LEFT, (name, at));
    }

    fn drag(&mut self, from: (f64, f64), to: (f64, f64)) {
        drag(&mut self.dom, self.viewport, Hand::LEFT, [from, to]);
    }

    fn key(&mut self, key: &str, modifiers: Modifiers) {
        press(&mut self.dom, self.frame, key, modifiers);
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    /// Arrasta o controle `label` da barra até `value` e solta.
    fn slide(&mut self, bar: &Listeners, label: &str, value: &str) {
        let slider = bar.with_attr("aria-label", label);
        type_text(&self.dom, slider, value);
        set_event_converter(Box::new(SerializedHtmlEventConverter));
        super::light_tool::release_slider(&mut self.dom, slider, value);
    }
}

#[test]
fn a_click_picks_the_light_with_its_bar_and_hint() {
    let mut scene = lit_room();
    scene.click(FIRST_LIGHT);
    let html = scene.html();
    for text in [
        "1 luz selecionada",
        "class=\"selection-box\"",
        "class=\"selection-radius\" cx=\"210\" cy=\"210\" r=\"280\"",
        "Arraste para mover · Ctrl+D duplica · Del apaga",
        "data-action=\"duplicate\"",
        "data-action=\"delete\"",
    ] {
        assert!(html.contains(text), "{text}: {html}");
    }
    assert!(!html.contains("class=\"selection-handle\""), "{html}");
}

#[test]
fn the_marker_wins_over_the_area_under_it() {
    let mut scene = lit_room();
    scene.click(FIRST_LIGHT);
    scene.drag(FIRST_LIGHT, AREA);
    assert_eq!(scene.lights()[0].position, point(2.0, 5.0));
    scene.click((700.0, 560.0));
    scene.click(AREA);
    let html = scene.html();
    assert!(html.contains("1 luz selecionada"), "{html}");
}

#[test]
fn an_area_gets_the_box_with_8_handles_and_its_bar() {
    let mut scene = lit_room();
    scene.click(AREA);
    let html = scene.html();
    for text in [
        "1 área selecionada",
        "Escuridão mágica",
        "Arraste para mover · alças redimensionam · Ctrl+D duplica · Del apaga",
    ] {
        assert!(html.contains(text), "{text}: {html}");
    }
    assert_eq!(
        html.matches("class=\"selection-handle\"").count(),
        8,
        "{html}"
    );
}

#[test]
fn shift_and_the_box_select_lights_and_areas_together() {
    let mut scene = lit_room();
    scene.click(FIRST_LIGHT);
    scene.shift_click(SECOND_LIGHT);
    assert!(scene.html().contains("2 luzes selecionadas"));
    scene.shift_click(SECOND_LIGHT);
    assert!(scene.html().contains("1 luz selecionada"));

    scene.drag((35.0, 35.0), (700.0, 560.0));
    let html = scene.html();
    assert!(html.contains("3 itens selecionados"), "{html}");
    assert!(!html.contains("class=\"selection-handle\""), "{html}");
}

#[test]
fn moving_lights_and_areas_is_one_step_of_undo() {
    let mut scene = lit_room();
    scene.drag((35.0, 35.0), (700.0, 560.0));
    scene.mouse_at("mousedown", FIRST_LIGHT);
    scene.mouse_at("mousemove", (350.0, 210.0));
    let html = scene.html();
    assert!(html.contains("class=\"light-marker\" cx=\"350\""), "{html}");
    assert_eq!(scene.lights()[0].position, point(2.0, 2.0));
    scene.mouse_at("mouseup", (350.0, 210.0));
    assert_eq!(scene.lights()[0].position, point(4.0, 2.0));
    assert_eq!(scene.lights()[1].position, point(10.0, 2.0));
    assert_eq!(
        scene.areas()[0].geometry.bounds(),
        rect((3.0, 4.0), (5.0, 6.0))
    );

    scene.key("z", Modifiers::CONTROL);
    assert_eq!(scene.lights()[1].position, point(8.0, 2.0));
    assert_eq!(
        scene.areas()[0].geometry.bounds(),
        rect((1.0, 4.0), (3.0, 6.0))
    );
}

#[test]
fn a_handle_resizes_the_area() {
    let mut scene = lit_room();
    scene.click(AREA);
    scene.drag((280.0, 490.0), (420.0, 560.0));
    assert_eq!(
        scene.areas()[0].geometry.bounds(),
        rect((1.0, 4.0), (5.0, 7.0))
    );
}

#[test]
fn ctrl_d_copies_half_a_cell_away_and_del_removes_each_in_one_step() {
    let mut scene = lit_room();
    scene.drag((35.0, 35.0), (700.0, 560.0));
    scene.key("d", Modifiers::CONTROL);
    let (lights, areas) = (scene.lights(), scene.areas());
    assert_eq!((lights.len(), areas.len()), (4, 2));
    assert_eq!(lights[2].position, point(2.5, 2.5));
    assert_eq!(areas[1].geometry.bounds(), rect((1.5, 4.5), (3.5, 6.5)));
    assert!(scene.html().contains("3 itens selecionados"));

    scene.key("Delete", Modifiers::empty());
    assert_eq!((scene.lights().len(), scene.areas().len()), (2, 1));
    scene.key("z", Modifiers::CONTROL);
    assert_eq!((scene.lights().len(), scene.areas().len()), (4, 2));
    scene.key("z", Modifiers::CONTROL);
    assert_eq!((scene.lights().len(), scene.areas().len()), (2, 1));
}

#[test]
fn the_bar_duplicates_and_deletes() {
    let mut scene = lit_room();
    let bar = scene.click(FIRST_LIGHT);
    mouse(
        &scene.dom,
        "click",
        bar.with_attr("data-action", "duplicate"),
    );
    rerender(&mut scene.dom);
    assert_eq!(scene.lights().len(), 3);

    let mut scene = lit_room();
    let bar = scene.click(AREA);
    mouse(&scene.dom, "click", bar.with_attr("data-action", "delete"));
    rerender(&mut scene.dom);
    assert_eq!(scene.areas(), Vec::new());
}

#[test]
fn the_light_bar_shows_a_dash_when_values_differ_and_changes_only_that_one() {
    let mut scene = lit_room();
    let bar = scene.click(FIRST_LIGHT);
    scene.slide(&bar, "Raio", "8");
    assert!((scene.lights()[0].source.radius.get() - 8.0).abs() < f32::EPSILON);
    scene.slide(&bar, "Intensidade", "40");

    scene.click((700.0, 560.0));
    // Os ouvintes são os de quando a barra nasceu: o Shift só a atualiza.
    let bar = scene.click(SECOND_LIGHT);
    scene.shift_click(FIRST_LIGHT);
    let html = scene.html();
    assert!(
        html.contains(r#"aria-label="Raio: valor" value="""#),
        "{html}"
    );
    assert!(
        html.contains(r#"aria-label="Suavidade: valor" value="50""#),
        "{html}"
    );
    // A suavidade vale para as duas; raio e intensidade ficam de cada uma.
    scene.slide(&bar, "Suavidade", "20");
    let lights = scene.lights();
    for light in &lights {
        assert!((light.source.softness.get() - 0.2).abs() < f32::EPSILON);
    }
    assert!((lights[0].source.radius.get() - 8.0).abs() < f32::EPSILON);
    assert!((lights[1].source.radius.get() - 4.0).abs() < f32::EPSILON);
    scene.key("z", Modifiers::CONTROL);
    assert!((scene.lights()[0].source.softness.get() - 0.5).abs() < f32::EPSILON);
    assert!((scene.lights()[1].source.softness.get() - 0.5).abs() < f32::EPSILON);
}

#[test]
fn the_area_bar_changes_the_effect_of_the_selected_area() {
    let mut scene = lit_room();
    let bar = scene.click(AREA);
    mouse(
        &scene.dom,
        "click",
        bar.with_attr("aria-label", "Escuridão mágica"),
    );
    rerender(&mut scene.dom);
    assert_eq!(scene.areas()[0].effect, AreaEffect::MagicDarkness);
    scene.key("z", Modifiers::CONTROL);
    assert_ne!(scene.areas()[0].effect, AreaEffect::MagicDarkness);
}

#[test]
fn releasing_without_moving_adds_no_step_of_undo() {
    let mut scene = lit_room();
    scene.drag(FIRST_LIGHT, (215.0, 215.0));
    scene.key("z", Modifiers::CONTROL);
    assert_eq!(scene.areas(), Vec::new(), "the undo took the area");
}

#[test]
fn undo_during_a_drag_gives_up_the_gesture() {
    let mut scene = lit_room();
    scene.click(FIRST_LIGHT);
    scene.drag(FIRST_LIGHT, (210.0, 280.0));
    scene.mouse_at("mousedown", (210.0, 280.0));
    scene.mouse_at("mousemove", (350.0, 280.0));
    scene.key("z", Modifiers::CONTROL);
    scene.mouse_at("mouseup", (350.0, 280.0));
    assert_eq!(scene.lights()[0].position, point(2.0, 2.0));
}

#[test]
fn a_locked_or_hidden_layer_selects_nothing() {
    for action in ["Travar “Iluminação”", "Ocultar “Iluminação”"] {
        let (mut dom, listeners, snapshot) = watched_frame();
        let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
        let frame = listeners.of("keydown")[0];
        pan_one_cell(&mut dom, viewport);
        mouse(&dom, "click", listeners.with_attr("title", "Iluminação"));
        rerender(&mut dom);
        press(&mut dom, frame, "i", Modifiers::empty());
        click(&mut dom, viewport, FIRST_LIGHT);
        press(&mut dom, frame, "v", Modifiers::empty());
        mouse(&dom, "click", listeners.with_attr("aria-label", action));
        rerender(&mut dom);
        click(&mut dom, viewport, FIRST_LIGHT);
        press(&mut dom, frame, "Delete", Modifiers::empty());
        let html = dioxus_ssr::render(&dom);
        assert!(!html.contains("selecionada"), "{action}: {html}");
        let document = snapshot.document();
        let layer = document.layer(LayerId::FOURTH).expect("the lighting layer");
        assert_eq!(layer.lights().len(), 1, "{action}");
    }
}
