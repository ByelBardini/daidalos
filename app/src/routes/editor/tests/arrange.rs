//! Espelho e ordem sobre formas e paredes na moldura: teclas, botões da barra
//! e dica do rodapé, cada gesto um passo de undo.

use daidalos_core::document::{AreaFill, LayerId, ShapeId, Wall};
use daidalos_core::geometry::WorldRect;
use dioxus::core::ElementId;
use dioxus::html::Modifiers;
use dioxus::html::input_data::MouseButton;
use dioxus::prelude::*;

use super::drawing::{Hand, Snapshot, click, drag, pan_one_cell, point, pointer, watched_frame};
use super::map_editing::press;
use super::walls::press_key;
use crate::routes::library::fixtures::dom_events::{Listeners, mouse, rerender};

const SHIFT_LEFT: Hand = Hand {
    button: MouseButton::Primary,
    modifiers: Modifiers::SHIFT,
};

struct Scene {
    dom: VirtualDom,
    frame: ElementId,
    viewport: ElementId,
    start: Listeners,
    snapshot: Snapshot,
}

/// A moldura com a origem do mundo em (−1, −1) da tela, a 70 px por célula.
fn blank() -> Scene {
    let (mut dom, start, snapshot) = watched_frame();
    let viewport = start.with_attr("aria-label", "Viewport do mapa");
    let frame = start.of("keydown")[0];
    pan_one_cell(&mut dom, viewport);
    Scene {
        dom,
        frame,
        viewport,
        start,
        snapshot,
    }
}

impl Scene {
    fn key(&mut self, key: &str) -> Listeners {
        press(&mut self.dom, self.frame, key, Modifiers::empty())
    }

    fn undo(&mut self) {
        press(&mut self.dom, self.frame, "z", Modifiers::CONTROL);
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    fn boxes(&self) -> Vec<WorldRect> {
        let shapes = self.snapshot.shapes();
        shapes.iter().map(AreaFill::bounds).collect()
    }

    fn ids(&self) -> Vec<ShapeId> {
        let shapes = self.snapshot.shapes();
        shapes.iter().map(AreaFill::id).collect()
    }

    fn walls(&self) -> Vec<Wall> {
        let document = self.snapshot.document();
        let layer = document.layer(LayerId::SECOND).expect("the walls layer");
        layer.walls().to_vec()
    }

    fn click_at(&mut self, at: (f64, f64)) -> Listeners {
        click(&mut self.dom, self.viewport, at)
    }

    fn shift_click(&mut self, at: (f64, f64)) {
        pointer(&mut self.dom, self.viewport, SHIFT_LEFT, ("mousedown", at));
        pointer(&mut self.dom, self.viewport, SHIFT_LEFT, ("mouseup", at));
    }
}

/// A sala `(1,1)-(9,7)` e o nicho `(10,1)-(12,3)`, com a Selecionar ativa.
fn rooms() -> Scene {
    let mut scene = blank();
    scene.key("r");
    for gesture in [
        [(140.0, 140.0), (700.0, 560.0)],
        [(770.0, 140.0), (910.0, 280.0)],
    ] {
        drag(&mut scene.dom, scene.viewport, Hand::LEFT, gesture);
    }
    scene.key("v");
    scene
}

fn both_rooms() -> Scene {
    let mut scene = rooms();
    scene.click_at((420.0, 350.0));
    scene.shift_click((840.0, 210.0));
    scene
}

/// A parede de (1,1) a (9,1), com uma porta em x = 2,25, e a de (1,4) a (9,4).
fn walls_with_door() -> Scene {
    let mut scene = blank();
    mouse(
        &scene.dom,
        "click",
        scene.start.with_attr("title", "Paredes"),
    );
    scene.dom.render_immediate_to_vec();
    for row in [140.0, 350.0] {
        scene.key("w");
        scene.click_at((140.0, row));
        scene.click_at((700.0, row));
        press_key(&mut scene.dom, scene.frame, Key::Enter);
    }
    scene.key("d");
    scene.click_at((210.0, 140.0));
    scene.key("v");
    scene
}

fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> WorldRect {
    WorldRect::from_corners(point(x0, y0), point(x1, y1))
}

/// O x, no mundo, do centro da primeira porta da parede.
fn door_x(wall: &Wall) -> f32 {
    let (start, end) = (wall.points()[0], wall.points()[1]);
    start.x() + (end.x() - start.x()) * wall.openings()[0].center.get()
}

#[test]
fn each_mirror_key_is_one_step_of_undo() {
    let mut scene = both_rooms();
    let before = scene.boxes();
    scene.key("x");
    let mirrored = [rect(4.0, 1.0, 12.0, 7.0), rect(1.0, 1.0, 3.0, 3.0)];
    assert_eq!(scene.boxes(), mirrored);
    scene.key("y");
    let turned = [rect(4.0, 1.0, 12.0, 7.0), rect(1.0, 5.0, 3.0, 7.0)];
    assert_eq!(scene.boxes(), turned);
    scene.undo();
    assert_eq!(scene.boxes(), mirrored);
    scene.undo();
    assert_eq!(scene.boxes(), before);
}

#[test]
fn bracket_keys_move_the_shape_in_the_order() {
    let mut scene = rooms();
    scene.click_at((840.0, 210.0));
    let ids = scene.ids();
    scene.key("[");
    assert_eq!(scene.ids(), [ids[1], ids[0]]);
    scene.key("]");
    assert_eq!(scene.ids(), ids);
    scene.undo();
    assert_eq!(scene.ids(), [ids[1], ids[0]]);
}

#[test]
fn key_at_the_end_already_adds_no_undo_step() {
    let mut scene = rooms();
    scene.click_at((840.0, 210.0));
    scene.key("]");
    scene.undo();
    assert_eq!(
        scene.ids().len(),
        1,
        "undo went straight to the second room"
    );
}

#[test]
fn the_shape_bar_has_the_four_buttons_and_they_act() {
    let mut scene = rooms();
    let bar = scene.click_at((840.0, 210.0));
    let html = scene.html();
    for label in [
        "Espelhar na horizontal (X)",
        "Espelhar na vertical (Y)",
        "Trazer para frente (])",
        "Enviar para trás ([)",
        "X e Y espelham · ] e [ mudam a ordem",
    ] {
        assert!(html.contains(label), "{label}: {html}");
    }
    let ids = scene.ids();
    mouse(&scene.dom, "click", bar.with_attr("data-action", "to-back"));
    rerender(&mut scene.dom);
    assert_eq!(scene.ids(), [ids[1], ids[0]]);
}

#[test]
fn mirroring_walls_takes_the_doors_along() {
    let mut scene = walls_with_door();
    scene.click_at((490.0, 140.0));
    assert!((door_x(&scene.walls()[0]) - 2.25).abs() < 1e-4);
    scene.key("x");
    let walls = scene.walls();
    assert!((door_x(&walls[0]) - 7.75).abs() < 1e-4, "{walls:?}");
    assert!(walls[0].openings()[0].flip_y);
    scene.undo();
    assert!((door_x(&scene.walls()[0]) - 2.25).abs() < 1e-4);
}

#[test]
fn the_wall_bar_orders_the_walls_and_the_hint_says_so() {
    let mut scene = walls_with_door();
    let bar = scene.click_at((490.0, 140.0));
    let html = scene.html();
    for label in [
        "Espelhar na horizontal (X)",
        "Enviar para trás ([)",
        "X e Y espelham as paredes com as portas · ] e [ mudam a ordem",
    ] {
        assert!(html.contains(label), "{label}: {html}");
    }
    let first = scene.walls()[0].id();
    mouse(
        &scene.dom,
        "click",
        bar.with_attr("data-action", "to-front"),
    );
    rerender(&mut scene.dom);
    assert_eq!(scene.walls()[1].id(), first);
    scene.key("[");
    assert_eq!(scene.walls()[0].id(), first);
}

#[test]
fn a_locked_layer_ignores_the_keys() {
    let mut scene = both_rooms();
    let before = (scene.ids(), scene.boxes());
    let lock = scene.start.with_attr("aria-label", "Travar “Chão”");
    mouse(&scene.dom, "click", lock);
    rerender(&mut scene.dom);
    scene.key("x");
    scene.key("[");
    assert_eq!((scene.ids(), scene.boxes()), before);
}

#[test]
fn with_the_brush_the_brackets_still_change_the_size() {
    let mut scene = rooms();
    scene.click_at((840.0, 210.0));
    let ids = scene.ids();
    scene.key("b");
    let before = scene.html();
    scene.key("[");
    assert_ne!(scene.html(), before, "the brush bar shows the new width");
    assert_eq!(scene.ids(), ids);
}
