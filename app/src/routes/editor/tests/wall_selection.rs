//! A Selecionar na camada de Paredes pela moldura: clicar, mover, repintar e
//! apagar, cada gesto um passo de undo.

use daidalos_core::document::{LayerId, Wall};
use dioxus::core::ElementId;
use dioxus::html::Modifiers;
use dioxus::prelude::*;

use super::drawing::{Hand, Snapshot, click, drag, pan_one_cell, point, pointer, watched_frame};
use super::map_editing::press;
use super::walls::press_key;
use crate::routes::library::fixtures::dom_events::{Listeners, mouse};

struct Scene {
    dom: VirtualDom,
    frame: ElementId,
    viewport: ElementId,
    floor: ElementId,
    snapshot: Snapshot,
}

/// Parede de (1,1) a (9,1) desenhada e a Selecionar ativa.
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
    press(&mut dom, frame, "v", Modifiers::empty());
    Scene {
        dom,
        frame,
        viewport,
        floor: listeners.with_attr("title", "Chão"),
        snapshot,
    }
}

impl Scene {
    fn walls(&self) -> Vec<Wall> {
        let document = self.snapshot.document();
        let layer = document.layer(LayerId::SECOND).expect("the walls layer");
        layer.walls().to_vec()
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    fn undo(&mut self) {
        press(&mut self.dom, self.frame, "z", Modifiers::CONTROL);
    }
}

#[test]
fn clicking_the_wall_selects_it_with_the_bar_and_the_box() {
    let mut scene = scene();
    click(&mut scene.dom, scene.viewport, (350.0, 142.0));
    let html = scene.html();
    assert!(html.contains("1 parede selecionada"), "{html}");
    assert!(html.contains("class=\"selection-box\""), "{html}");
    assert!(!html.contains("selection-handle"), "{html}");
    press_key(&mut scene.dom, scene.frame, Key::Escape);
    assert!(!scene.html().contains("selection-box"));
}

#[test]
fn dragging_the_wall_moves_it_and_ctrl_z_brings_it_back() {
    let mut scene = scene();
    let gesture = [(350.0, 140.0), (350.0, 280.0)];
    drag(&mut scene.dom, scene.viewport, Hand::LEFT, gesture);
    assert_eq!(scene.walls()[0].points()[0], point(1.0, 3.0));
    scene.undo();
    assert_eq!(scene.walls()[0].points()[0], point(1.0, 1.0));
}

#[test]
fn leaving_the_viewport_gives_up_the_move() {
    let mut scene = scene();
    let (dom, viewport) = (&mut scene.dom, scene.viewport);
    pointer(dom, viewport, Hand::LEFT, ("mousedown", (350.0, 140.0)));
    pointer(dom, viewport, Hand::LEFT, ("mousemove", (350.0, 280.0)));
    pointer(dom, viewport, Hand::LEFT, ("mouseleave", (350.0, 280.0)));
    pointer(dom, viewport, Hand::LEFT, ("mouseup", (350.0, 280.0)));
    assert_eq!(scene.walls()[0].points()[0], point(1.0, 1.0));
}

#[test]
fn delete_removes_the_wall_and_ctrl_z_restores_it() {
    let mut scene = scene();
    click(&mut scene.dom, scene.viewport, (350.0, 140.0));
    press_key(&mut scene.dom, scene.frame, Key::Delete);
    assert_eq!(scene.walls(), Vec::new());
    scene.undo();
    assert_eq!(scene.walls().len(), 1);
}

#[test]
fn the_selection_bar_restyles_the_wall_in_one_step() {
    let (mut scene, listeners) = scene_with_bar();
    let heavy = listeners.with_attr("aria-label", "Muito grossa");
    mouse(&scene.dom, "click", heavy);
    scene.dom.render_immediate_to_vec();
    assert!((scene.walls()[0].thickness().get() - 0.5).abs() < f32::EPSILON);
    scene.undo();
    assert!((scene.walls()[0].thickness().get() - 0.2).abs() < f32::EPSILON);
}

#[test]
fn activating_the_floor_drops_the_wall_selection() {
    let mut scene = scene();
    click(&mut scene.dom, scene.viewport, (350.0, 140.0));
    mouse(&scene.dom, "click", scene.floor);
    scene.dom.render_immediate_to_vec();
    assert!(!scene.html().contains("selection-box"));
    assert!(!scene.html().contains("parede selecionada"));
}

/// A cena com a parede selecionada e os ouvintes da barra que apareceu.
fn scene_with_bar() -> (Scene, Listeners) {
    let mut scene = scene();
    let (viewport, at) = (scene.viewport, (350.0, 140.0));
    let listeners = pointer(&mut scene.dom, viewport, Hand::LEFT, ("mousedown", at));
    pointer(&mut scene.dom, viewport, Hand::LEFT, ("mouseup", at));
    (scene, listeners)
}
