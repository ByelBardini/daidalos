//! As alças de vértice pela moldura: arrastar, dividir, remover e o aviso.

use daidalos_core::document::{LayerId, Wall};
use daidalos_core::geometry::WorldPoint;
use dioxus::core::ElementId;
use dioxus::html::Modifiers;
use dioxus::prelude::*;

use super::drawing::{Hand, Snapshot, click, drag, pan_one_cell, point, pointer, watched_frame};
use super::map_editing::press;
use super::walls::press_key;
use crate::routes::library::fixtures::dom_events::mouse;

struct Scene {
    dom: VirtualDom,
    frame: ElementId,
    viewport: ElementId,
    snapshot: Snapshot,
}

/// Parede de (1,1) a (9,1) desenhada e selecionada com a Selecionar.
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
    click(&mut dom, viewport, (350.0, 140.0));
    Scene {
        dom,
        frame,
        viewport,
        snapshot,
    }
}

impl Scene {
    fn points(&self) -> Vec<WorldPoint> {
        let document = self.snapshot.document();
        let layer = document.layer(LayerId::SECOND).expect("the walls layer");
        let walls: Vec<&Wall> = layer.walls().iter().collect();
        walls
            .first()
            .map_or_else(Vec::new, |wall| wall.points().to_vec())
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    fn drag(&mut self, from: (f64, f64), to: (f64, f64)) {
        drag(&mut self.dom, self.viewport, Hand::LEFT, [from, to]);
    }

    fn double_click(&mut self, at: (f64, f64)) {
        pointer(&mut self.dom, self.viewport, Hand::LEFT, ("dblclick", at));
    }
}

#[test]
fn the_selected_wall_shows_vertex_and_midpoint_handles() {
    let scene = scene();
    let html = scene.html();
    assert_eq!(html.matches("class=\"vertex-handle\"").count(), 2, "{html}");
    assert_eq!(html.matches("class=\"midpoint-handle\"").count(), 1);
    assert!(html.contains("Arraste um ponto para mover"), "{html}");
}

#[test]
fn dragging_a_vertex_moves_only_it_in_one_step() {
    let mut scene = scene();
    scene.drag((700.0, 140.0), (700.0, 280.0));
    assert_eq!(scene.points(), vec![point(1.0, 1.0), point(9.0, 3.0)]);
    press(&mut scene.dom, scene.frame, "z", Modifiers::CONTROL);
    assert_eq!(scene.points(), vec![point(1.0, 1.0), point(9.0, 1.0)]);
}

#[test]
fn escape_during_the_drag_gives_it_up() {
    let mut scene = scene();
    let viewport = scene.viewport;
    pointer(
        &mut scene.dom,
        viewport,
        Hand::LEFT,
        ("mousedown", (700.0, 140.0)),
    );
    pointer(
        &mut scene.dom,
        viewport,
        Hand::LEFT,
        ("mousemove", (700.0, 280.0)),
    );
    press_key(&mut scene.dom, scene.frame, Key::Escape);
    pointer(
        &mut scene.dom,
        viewport,
        Hand::LEFT,
        ("mouseup", (700.0, 280.0)),
    );
    assert_eq!(scene.points(), vec![point(1.0, 1.0), point(9.0, 1.0)]);
}

#[test]
fn double_click_splits_and_delete_on_the_vertex_removes_it() {
    let mut scene = scene();
    scene.double_click((423.0, 140.0));
    assert_eq!(scene.points().len(), 3, "{:?}", scene.points());
    let middle = scene.points()[1];
    assert_eq!(middle, point(5.0, 1.0));
    click(&mut scene.dom, scene.viewport, (420.0, 140.0));
    press_key(&mut scene.dom, scene.frame, Key::Delete);
    assert_eq!(scene.points(), vec![point(1.0, 1.0), point(9.0, 1.0)]);
}

#[test]
fn delete_on_one_of_two_vertices_warns_and_keeps_the_wall() {
    let mut scene = scene();
    click(&mut scene.dom, scene.viewport, (700.0, 140.0));
    press_key(&mut scene.dom, scene.frame, Key::Delete);
    assert_eq!(scene.points().len(), 2);
    let html = scene.html();
    assert!(html.contains("status-bar__hint--warn"), "{html}");
    assert!(html.contains("use Del na parede"), "{html}");
}
