//! O traço da parede na moldura: os cliques viram `AddWall` na camada de
//! Paredes ativa, com o estilo da barra, e o Ctrl+Z a tira.

use daidalos_core::document::{LayerId, Paint, Wall};
use std::rc::Rc;

use dioxus::core::ElementId;
use dioxus::html::{
    Code, Location, Modifiers, PlatformEventData, SerializedHtmlEventConverter,
    SerializedKeyboardData, set_event_converter,
};
use dioxus::prelude::*;

use super::drawing::{Snapshot, click, pan_one_cell, point, watched_frame};
use super::map_editing::{press, settle};
use crate::editor::frame::WallStyle;
use crate::routes::library::fixtures::dom_events::{Listeners, mouse, rerender};

/// Uma tecla com nome (Enter, Escape) na moldura.
pub(super) fn press_key(dom: &mut VirtualDom, target: ElementId, key: Key) {
    set_event_converter(Box::new(SerializedHtmlEventConverter));
    let data = SerializedKeyboardData::new(
        key,
        Code::Unidentified,
        Location::Standard,
        false,
        Modifiers::empty(),
        false,
    );
    let event = PlatformEventData::new(Box::new(data));
    dom.runtime()
        .handle_event("keydown", Event::new(Rc::new(event), true), target);
    rerender(dom);
}

/// A moldura com a camada Paredes ativa e a ferramenta Parede; `frame` e
/// `viewport` são os alvos dos eventos.
struct WallScene {
    dom: VirtualDom,
    frame: ElementId,
    viewport: ElementId,
    snapshot: Snapshot,
    bar: Listeners,
}

impl WallScene {
    fn new() -> Self {
        let (mut dom, listeners, snapshot) = watched_frame();
        let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
        let frame = listeners.of("keydown")[0];
        pan_one_cell(&mut dom, viewport);
        let row = listeners.with_attr("title", "Paredes");
        mouse(&dom, "click", row);
        dom.render_immediate_to_vec();
        let bar = press(&mut dom, frame, "w", Modifiers::empty());
        Self {
            dom,
            frame,
            viewport,
            snapshot,
            bar,
        }
    }

    fn clicks(&mut self, points: &[(f64, f64)]) {
        for &at in points {
            click(&mut self.dom, self.viewport, at);
        }
    }

    fn key(&mut self, key: Key) {
        press_key(&mut self.dom, self.frame, key);
    }

    fn walls(&self) -> Vec<Wall> {
        let document = self.snapshot.document();
        let layer = document.layer(LayerId::SECOND).expect("the walls layer");
        layer.walls().to_vec()
    }
}

const CORNER: [(f64, f64); 3] = [(140.0, 140.0), (420.0, 140.0), (420.0, 350.0)];

#[test]
fn enter_adds_an_open_wall_with_the_bar_style_and_ctrl_z_takes_it_out() {
    let mut scene = WallScene::new();
    let thick = scene.bar.with_attr("aria-label", "Grossa");
    mouse(&scene.dom, "click", thick);
    rerender(&mut scene.dom);
    scene.clicks(&CORNER);
    scene.key(Key::Enter);
    let walls = scene.walls();
    assert_eq!(walls.len(), 1, "{walls:?}");
    assert_eq!(
        walls[0].points(),
        &[point(1.0, 1.0), point(5.0, 1.0), point(5.0, 4.0)]
    );
    assert!(!walls[0].is_closed());
    assert!((walls[0].thickness().get() - 0.35).abs() < f32::EPSILON);
    assert_eq!(walls[0].paint(), &WallStyle::default().paint);
    assert!(matches!(walls[0].paint(), Paint::Solid(_)));
    press(&mut scene.dom, scene.frame, "z", Modifiers::CONTROL);
    assert_eq!(scene.walls(), Vec::new());
}

#[test]
fn clicking_the_first_point_closes_the_wall() {
    let mut scene = WallScene::new();
    scene.clicks(&CORNER);
    scene.clicks(&[(142.0, 141.0)]);
    let walls = scene.walls();
    assert_eq!(walls.len(), 1, "{walls:?}");
    assert!(walls[0].is_closed() && walls[0].points().len() == 3);
}

#[test]
fn draft_is_previewed_and_escape_gives_it_up() {
    let mut scene = WallScene::new();
    scene.clicks(&CORNER);
    assert!(dioxus_ssr::render(&scene.dom).contains("class=\"draft-path\""));
    scene.key(Key::Escape);
    scene.key(Key::Enter);
    assert!(!dioxus_ssr::render(&scene.dom).contains("draft-path"));
    assert_eq!(scene.walls(), Vec::new());
}

#[tokio::test]
async fn switching_tools_gives_up_the_draft() {
    let mut scene = WallScene::new();
    settle(&mut scene.dom).await;
    scene.clicks(&CORNER);
    press(&mut scene.dom, scene.frame, "v", Modifiers::empty());
    settle(&mut scene.dom).await;
    press(&mut scene.dom, scene.frame, "w", Modifiers::empty());
    settle(&mut scene.dom).await;
    scene.key(Key::Enter);
    assert_eq!(scene.walls(), Vec::new());
}

#[test]
fn floor_layer_takes_no_wall() {
    let (mut dom, listeners, snapshot) = watched_frame();
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    let frame = listeners.of("keydown")[0];
    press(&mut dom, frame, "w", Modifiers::empty());
    for at in CORNER {
        click(&mut dom, viewport, at);
    }
    press_key(&mut dom, frame, Key::Enter);
    let html = dioxus_ssr::render(&dom);
    assert!(!html.contains("draft-path"), "{html}");
    assert!(!html.contains("Próxima parede"), "{html}");
    let document = snapshot.document();
    let walls = document.layer(LayerId::SECOND).expect("walls layer");
    assert_eq!(walls.walls().len(), 0);
}
