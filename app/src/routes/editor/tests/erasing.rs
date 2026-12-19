//! A Borracha na moldura, em qualquer camada: a prévia antes de soltar, o
//! comando ao soltar (um Ctrl+Z), a barra, a dica e o cursor por camada.

use daidalos_core::document::{LayerId, MapDocument};
use dioxus::core::ElementId;
use dioxus::html::Modifiers;
use dioxus::prelude::*;

use super::drawing::{Hand, Snapshot, click, pan_one_cell, pointer, watched_frame};
use super::map_editing::press;
use super::size_wheel::spin;
use super::walls::press_key;
use crate::routes::library::fixtures::dom_events::{Listeners, mouse, rerender};

/// A origem do mundo em (−1, −1) da tela: (140, 140) é o mundo (1, 1).
struct Scene {
    dom: VirtualDom,
    frame: ElementId,
    viewport: ElementId,
    snapshot: Snapshot,
    listeners: Listeners,
}

fn scene_on(layer: &str) -> Scene {
    let (mut dom, listeners, snapshot) = watched_frame();
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    let frame = listeners.of("keydown")[0];
    pan_one_cell(&mut dom, viewport);
    mouse(&dom, "click", listeners.with_attr("title", layer));
    rerender(&mut dom);
    Scene {
        dom,
        frame,
        viewport,
        snapshot,
        listeners,
    }
}

impl Scene {
    fn key(&mut self, key: &str, modifiers: Modifiers) -> Listeners {
        press(&mut self.dom, self.frame, key, modifiers)
    }

    fn click(&mut self, at: (f64, f64)) {
        click(&mut self.dom, self.viewport, at);
    }

    fn at(&mut self, name: &str, at: (f64, f64)) {
        pointer(&mut self.dom, self.viewport, Hand::LEFT, (name, at));
    }

    fn drag(&mut self, from: (f64, f64), to: (f64, f64)) {
        self.at("mousedown", from);
        self.at("mousemove", to);
        self.at("mouseup", to);
    }

    fn undo(&mut self) {
        self.key("z", Modifiers::CONTROL);
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    fn document(&self) -> MapDocument {
        self.snapshot.document()
    }

    fn walls(&self) -> usize {
        let document = self.document();
        let layer = document.layer(LayerId::SECOND).expect("the walls layer");
        layer.walls().len()
    }

    fn objects(&self) -> usize {
        let document = self.document();
        let layer = document.layer(LayerId::THIRD).expect("the objects layer");
        layer.objects().len()
    }

    fn lights(&self) -> usize {
        let document = self.document();
        let layer = document.layer(LayerId::FOURTH).expect("the lighting layer");
        layer.lights().len()
    }

    fn notes(&self) -> usize {
        let document = self.document();
        let layer = document.layer(LayerId::FIFTH).expect("the notes layer");
        layer.notes().len()
    }
}

/// Uma parede de (0, 0) a (8, 0) e a Borracha na mão. O viewport dos testes
/// mede 0 × 0: só o que toca a origem do mundo é desenhado.
fn one_wall() -> Scene {
    let mut scene = scene_on("Paredes");
    scene.key("w", Modifiers::empty());
    scene.click((70.0, 70.0));
    scene.click((630.0, 70.0));
    press_key(&mut scene.dom, scene.frame, Key::Enter);
    scene.key("e", Modifiers::empty());
    scene
}

/// A origem do mundo, onde os marcadores são desenhados.
const SPOT: (f64, f64) = (70.0, 70.0);
/// O arraste que atravessa a parede no meio.
const ACROSS: [(f64, f64); 2] = [(350.0, 0.0), (350.0, 140.0)];

/// Um barril na origem e a Borracha na mão.
fn one_object() -> Scene {
    let mut scene = scene_on("Objetos");
    let tool = scene.key("o", Modifiers::empty());
    mouse(&scene.dom, "click", tool.with_attr("title", "Barril"));
    rerender(&mut scene.dom);
    scene.click(SPOT);
    scene.key("e", Modifiers::empty());
    scene
}

fn one_light() -> Scene {
    let mut scene = scene_on("Iluminação");
    scene.key("i", Modifiers::empty());
    scene.click(SPOT);
    scene.key("e", Modifiers::empty());
    scene
}

fn one_note() -> Scene {
    let mut scene = scene_on("Notas");
    scene.key("n", Modifiers::empty());
    scene.click(SPOT);
    scene.key("e", Modifiers::empty());
    scene
}

/// Quantas vezes `piece` aparece na tela.
fn drawn(html: &str, piece: &str) -> usize {
    html.matches(piece).count()
}

/// O desenho do mapa, sem a prévia do cursor.
fn map_svg(html: &str) -> String {
    let start = html.find("class=\"viewport-canvas\"").expect("the map svg");
    let end = html.find("class=\"side-panels\"").expect("the panels");
    let svg = &html[start..end];
    let cursor = svg
        .find("<g class=\"draft-overlay\"")
        .unwrap_or_else(|| svg.find("</svg>").expect("the svg ends"));
    svg[..cursor].to_owned()
}

const IMAGE: &str = "<image";
const LIGHT: &str = "class=\"light-marker\"";
const PIN: &str = "class=\"note-pin\"";

#[test]
fn dragging_across_a_wall_cuts_it_and_one_undo_restores_it() {
    let mut scene = one_wall();
    scene.drag(ACROSS[0], ACROSS[1]);
    assert_eq!(scene.walls(), 2);
    scene.undo();
    assert_eq!(scene.walls(), 1);
}

#[test]
fn the_wall_cut_shows_before_the_button_is_released() {
    let mut scene = one_wall();
    let before = map_svg(&scene.html());
    scene.at("mousedown", ACROSS[0]);
    scene.at("mousemove", ACROSS[1]);
    let during = map_svg(&scene.html());
    assert_ne!(during, before);
    assert_eq!(scene.walls(), 1);
}

#[test]
fn the_item_mode_takes_the_whole_wall() {
    let mut scene = one_wall();
    scene.key("v", Modifiers::empty());
    let bar = scene.key("e", Modifiers::empty());
    mouse(
        &scene.dom,
        "click",
        bar.with_attr("data-option", "eraser-item"),
    );
    rerender(&mut scene.dom);
    scene.click((350.0, 70.0));
    assert_eq!(scene.walls(), 0);
}

#[test]
fn a_click_erases_an_object_a_light_and_a_note() {
    type Case = (fn() -> Scene, fn(&Scene) -> usize, &'static str);
    let cases: [Case; 3] = [
        (one_object, Scene::objects, IMAGE),
        (one_light, Scene::lights, LIGHT),
        (one_note, Scene::notes, PIN),
    ];
    for (build, count, mark) in cases {
        let mut scene = build();
        assert_eq!(count(&scene), 1, "{mark}");
        let before = drawn(&scene.html(), mark);
        scene.at("mousedown", SPOT);
        let during = scene.html();
        assert_eq!(drawn(&during, mark), before - 1, "preview: {during}");
        assert_eq!(count(&scene), 1, "{mark}: not erased before release");
        scene.at("mouseup", SPOT);
        assert_eq!(count(&scene), 0, "{mark}");
        scene.undo();
        assert_eq!(count(&scene), 1, "{mark}: one undo");
    }
}

#[test]
fn escape_gives_up_the_stroke_without_a_history_step() {
    let mut scene = one_wall();
    let before = map_svg(&scene.html());
    scene.at("mousedown", ACROSS[0]);
    scene.at("mousemove", ACROSS[1]);
    press_key(&mut scene.dom, scene.frame, Key::Escape);
    scene.at("mouseup", ACROSS[1]);
    assert_eq!(scene.walls(), 1);
    assert_eq!(map_svg(&scene.html()), before);
    scene.undo();
    assert_eq!(scene.walls(), 0, "the next undo is the wall itself");
}

#[test]
fn a_locked_layer_erases_nothing() {
    let mut scene = one_object();
    let lock = scene.listeners.with_attr("aria-label", "Travar “Objetos”");
    mouse(&scene.dom, "click", lock);
    scene.dom.render_immediate_to_vec();
    scene.click(SPOT);
    assert_eq!(scene.objects(), 1);
    assert!(!scene.html().contains("draft-brush"), "{}", scene.html());
}

#[test]
fn the_bar_has_modes_on_floor_and_walls_and_only_the_title_elsewhere() {
    let cases = [
        ("Chão", true, true),
        ("Paredes", true, false),
        ("Objetos", false, false),
        ("Iluminação", false, false),
        ("Notas", false, false),
    ];
    for (layer, modes, softness) in cases {
        let mut scene = scene_on(layer);
        scene.key("e", Modifiers::empty());
        let html = scene.html();
        assert!(
            html.contains("class=\"style-bar__title\">Borracha</span>"),
            "{layer}: {html}"
        );
        assert_eq!(html.contains(">Por onde passa</button>"), modes, "{layer}");
        assert_eq!(html.contains("aria-label=\"Largura\""), modes, "{layer}");
        assert_eq!(
            html.contains("aria-label=\"Desfoque\""),
            softness,
            "{layer}"
        );
    }
}

#[test]
fn the_status_hint_follows_the_layer() {
    const MARKER: &str = "Clique ou arraste para apagar o que estiver sob o cursor";
    let cases = [
        (
            "Chão",
            "Arraste para apagar · [ ] ou Shift+roda mudam a largura · Esc desiste",
        ),
        (
            "Paredes",
            "Arraste para recortar a parede · sobre uma porta ou janela, sai só ela",
        ),
        ("Objetos", MARKER),
        ("Iluminação", MARKER),
        ("Notas", MARKER),
    ];
    for (layer, hint) in cases {
        let mut scene = scene_on(layer);
        scene.key("e", Modifiers::empty());
        assert!(scene.html().contains(hint), "{layer}: {}", scene.html());
    }
}

#[test]
fn the_item_mode_on_walls_has_its_own_hint() {
    let mut scene = scene_on("Paredes");
    let bar = scene.key("e", Modifiers::empty());
    mouse(
        &scene.dom,
        "click",
        bar.with_attr("data-option", "eraser-item"),
    );
    rerender(&mut scene.dom);
    let hint = "Clique ou arraste para tirar a parede · sobre uma porta ou janela, sai só ela";
    assert!(scene.html().contains(hint), "{}", scene.html());
}

#[test]
fn brackets_and_shift_wheel_change_the_width_where_there_is_one() {
    const WIDER: &str = "aria-label=\"Largura: valor\" value=\"2,5\"";
    let mut scene = scene_on("Paredes");
    scene.key("e", Modifiers::empty());
    scene.key("]", Modifiers::empty());
    spin(
        &mut scene.dom,
        scene.viewport,
        (-100.0, 0.0),
        Modifiers::SHIFT,
    );
    let wider = "aria-label=\"Largura: valor\" value=\"3\"";
    assert!(scene.html().contains(wider), "{}", scene.html());
    scene.key("[", Modifiers::empty());
    assert!(scene.html().contains(WIDER), "{}", scene.html());
}

#[test]
fn a_layer_without_width_keeps_the_eraser_width_untouched() {
    let mut scene = scene_on("Objetos");
    scene.key("e", Modifiers::empty());
    scene.key("]", Modifiers::empty());
    spin(
        &mut scene.dom,
        scene.viewport,
        (-100.0, 0.0),
        Modifiers::SHIFT,
    );
    mouse(
        &scene.dom,
        "click",
        scene.listeners.with_attr("title", "Chão"),
    );
    rerender(&mut scene.dom);
    let html = scene.html();
    let same = "aria-label=\"Largura: valor\" value=\"2\"";
    assert!(html.contains(same), "{html}");
}

#[test]
fn the_cursor_is_the_width_where_there_are_modes_and_a_quarter_cell_elsewhere() {
    for (layer, radius) in [("Paredes", "70"), ("Objetos", "8.75")] {
        let mut scene = scene_on(layer);
        scene.key("e", Modifiers::empty());
        scene.at("mousemove", (210.0, 210.0));
        let circle = format!("class=\"draft-brush\" cx=\"210\" cy=\"210\" r=\"{radius}\"");
        assert!(scene.html().contains(&circle), "{layer}: {}", scene.html());
    }
}
