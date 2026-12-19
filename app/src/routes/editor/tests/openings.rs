//! A porta e a janela na moldura: o arraste sobre a parede vira `ReplaceWalls`
//! na camada de Paredes e o Ctrl+Z a tira.

use daidalos_core::document::{LayerId, Opening, OpeningKind, OpeningSprite};
use dioxus::core::ElementId;
use dioxus::html::Modifiers;
use dioxus::html::input_data::MouseButton;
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
    bar: Listeners,
}

/// Parede de (1,1) a (9,1) desenhada e a ferramenta Porta/Janela ativa.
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
    let bar = press(&mut dom, frame, "d", Modifiers::empty());
    Scene {
        dom,
        frame,
        viewport,
        snapshot,
        bar,
    }
}

impl Scene {
    fn openings(&self) -> Vec<Opening> {
        let document = self.snapshot.document();
        let layer = document.layer(LayerId::SECOND).expect("the walls layer");
        layer.walls()[0].openings().to_vec()
    }

    fn send(&mut self, name: &str, at: (f64, f64)) -> String {
        pointer(&mut self.dom, self.viewport, Hand::LEFT, (name, at));
        dioxus_ssr::render(&self.dom)
    }
}

#[test]
fn dragging_on_the_wall_adds_the_chosen_kind_and_ctrl_z_takes_it_out() {
    let mut scene = scene();
    let window = scene.bar.with_attr("aria-label", "Janela");
    mouse(&scene.dom, "click", window);
    rerender(&mut scene.dom);
    let gesture = [(210.0, 140.0), (385.0, 145.0)];
    drag(&mut scene.dom, scene.viewport, Hand::LEFT, gesture);
    let openings = scene.openings();
    assert_eq!(openings.len(), 1, "{openings:?}");
    assert_eq!(openings[0].kind, OpeningKind::Window);
    assert!((openings[0].width.get() - 2.5).abs() < 1e-5);
    press(&mut scene.dom, scene.frame, "z", Modifiers::CONTROL);
    assert_eq!(scene.openings(), Vec::new());
}

#[test]
fn hover_previews_and_away_from_walls_asks_for_one() {
    let mut scene = scene();
    let near = scene.send("mousemove", (350.0, 150.0));
    assert!(near.contains("class=\"draft-opening\""), "{near}");
    assert!(near.contains("Clique para colocar a porta"), "{near}");
    let far = scene.send("mousemove", (350.0, 400.0));
    assert!(!far.contains("draft-opening"), "{far}");
    let asks = "Passe o mouse sobre uma parede para encaixar a porta.";
    assert!(far.contains(asks), "{far}");
}

#[test]
fn dragging_labels_the_width() {
    let mut scene = scene();
    scene.send("mousedown", (210.0, 140.0));
    let html = scene.send("mousemove", (350.0, 140.0));
    assert!(html.contains(">2 células</text>"), "{html}");
    assert!(html.contains("Solte para colocar"), "{html}");
}

#[test]
fn escape_in_the_middle_of_the_drag_changes_nothing() {
    let mut scene = scene();
    scene.send("mousedown", (210.0, 140.0));
    press_key(&mut scene.dom, scene.frame, Key::Escape);
    scene.send("mouseup", (350.0, 140.0));
    assert_eq!(scene.openings(), Vec::new());
}

#[test]
fn floor_layer_has_no_opening_gesture() {
    let (mut dom, listeners, _snapshot) = watched_frame();
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    press(
        &mut dom,
        listeners.of("keydown")[0],
        "d",
        Modifiers::empty(),
    );
    pointer(
        &mut dom,
        viewport,
        Hand::LEFT,
        ("mousemove", (140.0, 140.0)),
    );
    let html = dioxus_ssr::render(&dom);
    assert!(!html.contains("Próxima abertura"), "{html}");
    assert!(!html.contains("draft-opening"), "{html}");
}

#[test]
fn the_bar_choice_and_x_and_y_reach_the_placed_opening() {
    let mut scene = scene();
    for label in ["Grade de ferro", "Aberta"] {
        let button = scene.bar.with_attr("aria-label", label);
        mouse(&scene.dom, "click", button);
        rerender(&mut scene.dom);
    }
    press(&mut scene.dom, scene.frame, "x", Modifiers::empty());
    press(&mut scene.dom, scene.frame, "y", Modifiers::empty());
    click(&mut scene.dom, scene.viewport, (350.0, 140.0));
    let placed = &scene.openings()[0];
    assert_eq!(placed.sprite, OpeningSprite::DoorGrate);
    assert!(placed.open && placed.flip_x && placed.flip_y, "{placed:?}");
}

#[test]
fn the_preview_draws_the_chosen_sprite_without_touching_the_map() {
    let mut scene = scene();
    let drawn = "opening-sprite-DoorGrate";
    let button = scene.bar.with_attr("aria-label", "Grade de ferro");
    mouse(&scene.dom, "click", button);
    rerender(&mut scene.dom);
    // Sem resize o viewport só desenha o que toca a célula da origem: leva a
    // origem a (1, 1), o começo da parede.
    let pan = [(140.0, 140.0), (0.0, 0.0)];
    let right = Hand {
        button: MouseButton::Secondary,
        modifiers: Modifiers::empty(),
    };
    drag(&mut scene.dom, scene.viewport, right, pan);
    let away = scene.send("mousemove", (280.0, 400.0));
    assert!(!away.contains(drawn), "{away}");
    let html = scene.send("mousemove", (280.0, 10.0));
    assert!(html.contains(drawn), "{html}");
    assert_eq!(scene.openings(), Vec::new());
}
