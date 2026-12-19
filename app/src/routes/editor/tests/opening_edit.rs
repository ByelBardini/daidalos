//! A abertura selecionada pela moldura: alças, largura, deslizar e a barra.

use daidalos_core::document::{LayerId, Opening, OpeningKind, OpeningSprite};
use dioxus::core::ElementId;
use dioxus::html::Modifiers;
use dioxus::prelude::*;

use super::drawing::{Hand, Snapshot, click, drag, pan_one_cell, pointer, watched_frame};
use super::map_editing::press;
use super::walls::press_key;
use crate::routes::library::fixtures::dom_events::{Listeners, mouse, rerender};

struct Scene {
    dom: VirtualDom,
    frame: ElementId,
    viewport: ElementId,
    snapshot: Snapshot,
}

/// Parede de (1,1) a (9,1) com uma porta de 1 célula centrada em x = 5, a
/// Selecionar ativa e nada selecionado.
fn scene() -> Scene {
    let (mut dom, listeners, snapshot) = watched_frame();
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    let frame = listeners.of("keydown")[0];
    pan_one_cell(&mut dom, viewport);
    mouse(&dom, "click", listeners.with_attr("title", "Paredes"));
    dom.render_immediate_to_vec();
    press(&mut dom, frame, "w", Modifiers::empty());
    click(&mut dom, viewport, (140.0, 140.0));
    click(&mut dom, viewport, (700.0, 140.0));
    press_key(&mut dom, frame, Key::Enter);
    press(&mut dom, frame, "d", Modifiers::empty());
    pointer(
        &mut dom,
        viewport,
        Hand::LEFT,
        ("mousemove", (385.0, 140.0)),
    );
    let gesture = [(385.0, 140.0), (455.0, 140.0)];
    drag(&mut dom, viewport, Hand::LEFT, gesture);
    press(&mut dom, frame, "v", Modifiers::empty());
    Scene {
        dom,
        frame,
        viewport,
        snapshot,
    }
}

impl Scene {
    fn door(&self) -> Opening {
        let document = self.snapshot.document();
        let layer = document.layer(LayerId::SECOND).expect("the walls layer");
        layer.walls()[0].openings()[0].clone()
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    fn at(&mut self, name: &str, point: (f64, f64)) -> Listeners {
        pointer(&mut self.dom, self.viewport, Hand::LEFT, (name, point))
    }

    fn drag(&mut self, from: (f64, f64), to: (f64, f64)) {
        drag(&mut self.dom, self.viewport, Hand::LEFT, [from, to]);
    }

    fn undo(&mut self) {
        press(&mut self.dom, self.frame, "z", Modifiers::CONTROL);
    }
}

#[test]
fn the_selected_opening_shows_two_handles_and_its_bar() {
    let mut scene = scene();
    click(&mut scene.dom, scene.viewport, (420.0, 140.0));
    let html = scene.html();
    assert_eq!(
        html.matches("class=\"opening-handle\"").count(),
        2,
        "{html}"
    );
    assert!(html.contains("1 abertura selecionada"), "{html}");
    assert!(html.contains("Arraste uma ponta"), "{html}");
}

#[test]
fn dragging_the_right_end_widens_it_in_one_step() {
    let mut scene = scene();
    click(&mut scene.dom, scene.viewport, (420.0, 140.0));
    scene.drag((455.0, 140.0), (560.0, 140.0));
    assert!(
        (scene.door().width.get() - 2.5).abs() < 0.01,
        "{:?}",
        scene.door()
    );
    scene.undo();
    assert!((scene.door().width.get() - 1.0).abs() < 0.01);
}

#[test]
fn dragging_the_middle_slides_and_escape_gives_it_up() {
    let mut scene = scene();
    scene.drag((420.0, 140.0), (280.0, 140.0));
    assert!(
        (scene.door().center.get() - 0.25).abs() < 0.01,
        "{:?}",
        scene.door()
    );
    let before = scene.door();
    scene.at("mousedown", (280.0, 140.0));
    scene.at("mousemove", (560.0, 140.0));
    press_key(&mut scene.dom, scene.frame, Key::Escape);
    scene.at("mouseup", (560.0, 140.0));
    assert_eq!(scene.door(), before);
}

#[test]
fn the_bar_turns_the_door_into_a_window_in_one_step() {
    let mut scene = scene();
    let listeners = scene.at("mousedown", (420.0, 140.0));
    scene.at("mouseup", (420.0, 140.0));
    mouse(
        &scene.dom,
        "click",
        listeners.with_attr("aria-label", "Janela"),
    );
    scene.dom.render_immediate_to_vec();
    assert_eq!(scene.door().kind, OpeningKind::Window);
    let marked = "aria-checked=\"true\" aria-label=\"Janela\"";
    assert!(scene.html().contains(marked), "{}", scene.html());
    scene.undo();
    assert_eq!(scene.door().kind, OpeningKind::Door);
}

#[test]
fn x_and_y_turn_the_selected_door_one_step_each() {
    let mut scene = scene();
    click(&mut scene.dom, scene.viewport, (420.0, 140.0));
    press(&mut scene.dom, scene.frame, "x", Modifiers::empty());
    press(&mut scene.dom, scene.frame, "y", Modifiers::empty());
    assert!(scene.door().flip_x && scene.door().flip_y);
    scene.undo();
    assert!(scene.door().flip_x && !scene.door().flip_y);
    scene.undo();
    assert!(!scene.door().flip_x);
}

#[test]
fn x_without_a_selected_opening_changes_nothing() {
    let mut scene = scene();
    press(&mut scene.dom, scene.frame, "x", Modifiers::empty());
    assert!(!scene.door().flip_x);
}

#[test]
fn the_bar_buttons_change_the_selected_door_one_step_each() {
    let mut scene = scene();
    let bar = scene.at("mousedown", (420.0, 140.0));
    scene.at("mouseup", (420.0, 140.0));
    for label in ["Trocar o lado da dobradiça (X)", "Porta dupla", "Aberta"] {
        mouse(&scene.dom, "click", bar.with_attr("aria-label", label));
        rerender(&mut scene.dom);
    }
    let door = scene.door();
    assert_eq!(door.sprite, OpeningSprite::DoorDouble);
    assert!(door.open && door.flip_x, "{door:?}");
    scene.undo();
    assert!(!scene.door().open);
    scene.undo();
    assert_eq!(scene.door().sprite, OpeningSprite::DoorWood);
    scene.undo();
    assert!(!scene.door().flip_x);
}
