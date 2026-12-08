//! A ferramenta Objeto na moldura: o escolhido no painel entra por
//! `AddObjects` na camada de Objetos, com snap, giro, escala e espelho.

use std::rc::Rc;

use daidalos_core::document::{LayerId, ObjectRef, PlacedObject};
use dioxus::core::ElementId;
use dioxus::html::geometry::{ClientPoint, Coordinates, ElementPoint, PagePoint, ScreenPoint};
use dioxus::html::input_data::{MouseButton, MouseButtonSet};
use dioxus::html::point_interaction::SerializedPointInteraction;
use dioxus::html::{
    Modifiers, PlatformEventData, SerializedHtmlEventConverter, SerializedWheelData,
    set_event_converter,
};
use dioxus::prelude::*;

use super::drawing::{Hand, Snapshot, click, pan_one_cell, point, pointer, watched_frame};
use super::map_editing::{frame_after, press};
use crate::routes::library::fixtures::dom_events::{Listeners, mouse, rerender};

struct Scene {
    dom: VirtualDom,
    frame: ElementId,
    viewport: ElementId,
    snapshot: Snapshot,
    /// Os ouvintes do painel e da barra, que nascem com a ferramenta.
    tool: Listeners,
}

/// A camada de Objetos ativa, a ferramenta Objeto e a origem do mundo em
/// (−1, −1) da tela.
fn scene() -> Scene {
    let (mut dom, listeners, snapshot) = watched_frame();
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    let frame = listeners.of("keydown")[0];
    pan_one_cell(&mut dom, viewport);
    mouse(&dom, "click", listeners.with_attr("title", "Objetos"));
    rerender(&mut dom);
    let tool = press(&mut dom, frame, "o", Modifiers::empty());
    Scene {
        dom,
        frame,
        viewport,
        snapshot,
        tool,
    }
}

impl Scene {
    /// Clica no Barril do painel.
    fn with_barrel() -> Self {
        let mut scene = scene();
        mouse(&scene.dom, "click", scene.tool.with_attr("title", "Barril"));
        rerender(&mut scene.dom);
        scene
    }

    fn click(&mut self, at: (f64, f64)) {
        click(&mut self.dom, self.viewport, at);
    }

    fn objects(&self) -> Vec<PlacedObject> {
        let document = self.snapshot.document();
        let layer = document.layer(LayerId::THIRD).expect("the objects layer");
        layer.objects().to_vec()
    }

    fn key(&mut self, key: &str, modifiers: Modifiers) {
        press(&mut self.dom, self.frame, key, modifiers);
    }

    fn wheel(&mut self, (x, y): (f64, f64), modifiers: Modifiers) {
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
                modifiers,
            ),
            delta_mode: 0,
            delta_x: x,
            delta_y: y,
            delta_z: 0.0,
        };
        let event = PlatformEventData::new(Box::new(data));
        self.dom
            .runtime()
            .handle_event("wheel", Event::new(Rc::new(event), true), self.viewport);
        rerender(&mut self.dom);
    }

    fn hover(&mut self, at: (f64, f64)) -> String {
        pointer(&mut self.dom, self.viewport, Hand::LEFT, ("mousemove", at));
        self.html()
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }
}

#[test]
fn the_tool_shows_the_panel_the_bar_and_the_hint() {
    let html = scene().html();
    assert!(html.contains("class=\"objects-panel\""), "{html}");
    assert!(html.contains("Próximo objeto"), "{html}");
    assert!(
        html.contains("Clique coloca · Shift+roda gira · Alt+roda escala · X e Y espelham"),
        "{html}"
    );
}

#[test]
fn click_places_the_chosen_object_on_the_half_cell_and_ctrl_z_takes_it_out() {
    let mut scene = Scene::with_barrel();
    scene.click((233.0, 190.0));

    let objects = scene.objects();
    assert_eq!(objects.len(), 1, "{objects:?}");
    assert_eq!(objects[0].position, point(2.5, 1.5));
    assert!(
        matches!(&objects[0].asset, ObjectRef::Builtin { id } if id.as_str() == "barril"),
        "{objects:?}"
    );

    scene.key("z", Modifiers::CONTROL);
    assert_eq!(scene.objects(), Vec::new());
}

#[test]
fn alt_releases_the_snap() {
    let mut scene = Scene::with_barrel();
    let alt = Hand {
        button: MouseButton::Primary,
        modifiers: Modifiers::ALT,
    };
    pointer(
        &mut scene.dom,
        scene.viewport,
        alt,
        ("mousedown", (233.0, 190.0)),
    );
    let position = scene.objects()[0].position;
    assert!(
        (position.x() - 2.328_571).abs() < 1e-4 && (position.y() - 1.714_285).abs() < 1e-4,
        "{position:?}"
    );
}

#[test]
fn right_button_does_not_place() {
    let mut scene = Scene::with_barrel();
    pan_one_cell(&mut scene.dom, scene.viewport);
    assert_eq!(scene.objects(), Vec::new());
}

#[test]
fn without_a_chosen_object_the_click_does_nothing() {
    let mut scene = scene();
    scene.click((210.0, 210.0));
    assert_eq!(scene.objects(), Vec::new());
    assert!(!scene.hover((210.0, 210.0)).contains("draft-object"));
}

#[test]
fn the_preview_follows_the_cursor_without_entering_the_map() {
    let mut scene = Scene::with_barrel();
    let html = scene.hover((210.0, 210.0));
    assert!(html.contains("class=\"draft-object\""), "{html}");
    assert!(html.contains("translate(210 210)"), "{html}");
    assert_eq!(scene.objects(), Vec::new());
}

#[test]
fn wheel_with_shift_or_alt_and_the_keys_change_the_next_object_without_zoom() {
    let mut scene = Scene::with_barrel();
    scene.wheel((100.0, 0.0), Modifiers::SHIFT);
    scene.wheel((0.0, -100.0), Modifiers::ALT);
    scene.key("x", Modifiers::empty());
    scene.key("y", Modifiers::empty());

    let html = scene.html();
    assert!(html.contains(">15°<") && html.contains(">110 %<"), "{html}");
    assert!(
        html.contains("<span class=\"status-bar__zoom-value\">100 %</span>"),
        "{html}"
    );

    scene.click((210.0, 210.0));
    let object = &scene.objects()[0];
    assert_eq!(object.rotation.degrees(), 15.0);
    assert_eq!(object.scale.get(), 1.1);
    assert!(object.flip_x && object.flip_y);
}

#[test]
fn a_plain_wheel_still_zooms() {
    let mut scene = Scene::with_barrel();
    scene.wheel((0.0, -100.0), Modifiers::empty());
    let html = scene.html();
    assert!(
        !html.contains("<span class=\"status-bar__zoom-value\">100 %</span>"),
        "{html}"
    );
}

#[test]
fn a_floor_layer_disables_the_tool_with_the_reason() {
    let mut dom = frame_after(Vec::new());
    let frame = crate::routes::library::fixtures::dom_events::mount(&mut dom).of("keydown")[0];
    press(&mut dom, frame, "o", Modifiers::empty());
    let html = dioxus_ssr::render(&dom);
    assert!(
        html.contains("aria-label=\"Objeto (O)\" aria-pressed=\"true\" disabled"),
        "{html}"
    );
    assert!(
        html.contains("Objetos só vão numa camada de objetos."),
        "{html}"
    );
    assert!(!html.contains("objects-panel"), "{html}");
    assert!(!html.contains("Próximo objeto"), "{html}");
}

/// A moldura sem a `IdSource` no contexto.
#[test]
fn without_an_id_source_the_click_changes_nothing() {
    let mut dom = frame_after(Vec::new());
    let listeners = crate::routes::library::fixtures::dom_events::mount(&mut dom);
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    let frame = listeners.of("keydown")[0];
    mouse(&dom, "click", listeners.with_attr("title", "Objetos"));
    rerender(&mut dom);
    let tool = press(&mut dom, frame, "o", Modifiers::empty());
    mouse(&dom, "click", tool.with_attr("title", "Barril"));
    rerender(&mut dom);
    click(&mut dom, viewport, (210.0, 210.0));
    let html = dioxus_ssr::render(&dom);
    assert!(!html.contains("<use "), "{html}");
}
