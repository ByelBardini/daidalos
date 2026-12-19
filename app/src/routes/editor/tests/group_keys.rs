//! Ctrl+G, Ctrl+Shift+G e o botão Agrupar/Desagrupar na moldura.

use std::rc::Rc;

use daidalos_core::document::{GroupId, LayerId};
use dioxus::core::ElementId;
use dioxus::html::{
    Code, Location, Modifiers, PlatformEventData, SerializedHtmlEventConverter,
    SerializedKeyboardData, set_event_converter,
};
use dioxus::prelude::*;

use super::drawing::{Hand, Snapshot, click, drag, pan_one_cell, pointer, watched_frame};
use super::map_editing::press;
use crate::routes::library::fixtures::dom_events::{Listeners, mouse, rerender};

const CTRL: Modifiers = Modifiers::CONTROL;

struct Scene {
    dom: VirtualDom,
    listeners: Listeners,
    frame: ElementId,
    viewport: ElementId,
    snapshot: Snapshot,
    /// Os ouvintes criados ao soltar a caixa: os da barra da seleção.
    bar: Option<Listeners>,
}

impl Scene {
    fn empty() -> Self {
        let (mut dom, listeners, snapshot) = watched_frame();
        let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
        let frame = listeners.of("keydown")[0];
        pan_one_cell(&mut dom, viewport);
        Self {
            dom,
            listeners,
            frame,
            viewport,
            snapshot,
            bar: None,
        }
    }

    fn layer(&mut self, name: &str) {
        mouse(&self.dom, "click", self.listeners.with_attr("title", name));
        rerender(&mut self.dom);
    }

    /// Dois barris, selecionados em caixa.
    fn barrels() -> Self {
        let mut scene = Self::empty();
        scene.layer("Objetos");
        let tool = scene.key("o", Modifiers::empty());
        mouse(&scene.dom, "click", tool.with_attr("title", "Barril"));
        rerender(&mut scene.dom);
        scene.click((210.0, 210.0));
        scene.click((490.0, 210.0));
        scene.box_select();
        scene
    }

    /// Dois retângulos no chão, selecionados em caixa.
    fn shapes() -> Self {
        let mut scene = Self::empty();
        scene.key("r", Modifiers::empty());
        for corners in [
            [(140.0, 140.0), (210.0, 210.0)],
            [(420.0, 140.0), (490.0, 210.0)],
        ] {
            drag(&mut scene.dom, scene.viewport, Hand::LEFT, corners);
        }
        scene.box_select();
        scene
    }

    /// Duas paredes retas, selecionadas em caixa.
    fn walls() -> Self {
        let mut scene = Self::empty();
        scene.layer("Paredes");
        scene.key("w", Modifiers::empty());
        for y in [140.0, 280.0] {
            scene.click((140.0, y));
            scene.click((490.0, y));
            scene.click((490.0, y));
            scene.pointer("dblclick", (490.0, y));
        }
        scene.box_select();
        scene
    }

    /// Duas luzes, selecionadas em caixa.
    fn lights() -> Self {
        let mut scene = Self::empty();
        scene.layer("Iluminação");
        scene.key("i", Modifiers::empty());
        scene.click((210.0, 210.0));
        scene.click((490.0, 210.0));
        scene.box_select();
        scene
    }

    fn box_select(&mut self) {
        self.key("v", Modifiers::empty());
        self.pointer("mousedown", (35.0, 35.0));
        self.pointer("mousemove", (600.0, 350.0));
        self.bar = Some(self.pointer("mouseup", (600.0, 350.0)));
    }

    fn pointer(&mut self, name: &str, at: (f64, f64)) -> Listeners {
        pointer(&mut self.dom, self.viewport, Hand::LEFT, (name, at))
    }

    fn click(&mut self, at: (f64, f64)) {
        click(&mut self.dom, self.viewport, at);
    }

    fn key(&mut self, key: &str, modifiers: Modifiers) -> Listeners {
        press(&mut self.dom, self.frame, key, modifiers)
    }

    /// Se a tecla deixou de chegar ao `WebView2`.
    fn swallows(&mut self, key: &str, modifiers: Modifiers) -> bool {
        set_event_converter(Box::new(SerializedHtmlEventConverter));
        let data = SerializedKeyboardData::new(
            Key::Character(key.to_owned()),
            Code::Unidentified,
            Location::Standard,
            false,
            modifiers,
            false,
        );
        let payload: Rc<dyn std::any::Any> = Rc::new(PlatformEventData::new(Box::new(data)));
        let event = Event::new(payload, true);
        self.dom
            .runtime()
            .handle_event("keydown", event.clone(), self.frame);
        rerender(&mut self.dom);
        !event.default_action_enabled()
    }

    /// O botão de grupo da barra: o mesmo elemento para as duas ações.
    fn group_button(&self) -> ElementId {
        let bar = self.bar.as_ref().expect("a selection bar");
        bar.with_attr("data-action", "group")
    }

    fn press_button(&mut self, button: ElementId) {
        mouse(&self.dom, "click", button);
        rerender(&mut self.dom);
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    fn offers(&self) -> Option<&'static str> {
        let html = self.html();
        ["group", "ungroup"]
            .into_iter()
            .find(|action| html.contains(&format!("data-action=\"{action}\"")))
    }

    fn object_groups(&self) -> Vec<Option<GroupId>> {
        let document = self.snapshot.document();
        let layer = document.layer(LayerId::THIRD).expect("the objects layer");
        layer.objects().iter().map(|object| object.group).collect()
    }
}

#[test]
fn ctrl_g_groups_the_objects_in_one_undo_step_and_ctrl_shift_g_ungroups() {
    let mut scene = Scene::barrels();
    assert_eq!(scene.offers(), Some("group"));
    assert!(scene.swallows("g", CTRL));
    let groups = scene.object_groups();
    assert!(groups[0].is_some() && groups[0] == groups[1], "{groups:?}");
    assert_eq!(scene.offers(), Some("ungroup"));
    let html = scene.html();
    assert!(html.contains("Grupo de 2 objetos"), "{html}");
    let hint = "Duplo clique pega um item · Ctrl+Shift+G desagrupa";
    assert!(html.contains(hint), "{html}");

    scene.key("z", CTRL);
    assert_eq!(scene.object_groups(), [None, None]);
    scene.key("g", CTRL);
    scene.key("G", CTRL | Modifiers::SHIFT);
    assert_eq!(scene.object_groups(), [None, None]);
    let html = scene.html();
    assert!(html.contains("2 objetos selecionados"), "{html}");
}

#[test]
fn ctrl_g_on_a_whole_group_changes_nothing_and_still_swallows_the_key() {
    let mut scene = Scene::barrels();
    scene.key("g", CTRL);
    let grouped = scene.object_groups();
    assert!(scene.swallows("g", CTRL));
    assert_eq!(scene.object_groups(), grouped);
}

#[test]
fn the_bar_button_groups_and_ungroups_with_the_shortcut_in_its_title() {
    let mut scene = Scene::barrels();
    let html = scene.html();
    assert!(html.contains("title=\"Agrupar (Ctrl+G)\""), "{html}");
    let button = scene.group_button();
    scene.press_button(button);
    assert!(scene.object_groups()[0].is_some());
    let html = scene.html();
    assert!(
        html.contains("title=\"Desagrupar (Ctrl+Shift+G)\""),
        "{html}"
    );
    scene.press_button(button);
    assert_eq!(scene.object_groups(), [None, None]);
}

#[test]
fn a_lone_item_has_no_button_and_an_isolated_member_offers_to_ungroup() {
    let mut scene = Scene::barrels();
    scene.click((900.0, 600.0));
    scene.click((210.0, 210.0));
    assert_eq!(scene.offers(), None);

    scene.box_select();
    scene.key("g", CTRL);
    scene.click((900.0, 600.0));
    scene.click((210.0, 210.0));
    scene.click((210.0, 210.0));
    scene.pointer("dblclick", (210.0, 210.0));
    let html = scene.html();
    assert!(html.contains("1 objeto selecionado"), "{html}");
    assert_eq!(scene.offers(), Some("ungroup"));
    assert!(scene.swallows("G", CTRL | Modifiers::SHIFT));
    assert_eq!(scene.object_groups(), [None, None]);
}

#[test]
fn shapes_group_from_the_keyboard_and_the_bar_follows() {
    let mut scene = Scene::shapes();
    assert_eq!(scene.offers(), Some("group"));
    scene.key("g", CTRL);
    assert_eq!(scene.offers(), Some("ungroup"));
    let shapes = scene.snapshot.shapes();
    assert!(shapes.iter().all(|shape| shape.group().is_some()));
    let html = scene.html();
    assert!(html.contains("Ctrl+Shift+G desagrupa"), "{html}");
}

#[test]
fn walls_group_from_the_keyboard_and_the_bar_follows() {
    let mut scene = Scene::walls();
    let html = scene.html();
    assert!(html.contains("2 paredes selecionadas"), "{html}");
    assert_eq!(scene.offers(), Some("group"));
    scene.key("g", CTRL);
    assert_eq!(scene.offers(), Some("ungroup"));
}

#[test]
fn a_locked_layer_does_not_group() {
    let mut scene = Scene::barrels();
    let lock = scene.listeners.with_attr("aria-label", "Travar “Objetos”");
    mouse(&scene.dom, "click", lock);
    rerender(&mut scene.dom);
    scene.key("g", CTRL);
    assert_eq!(scene.object_groups(), [None, None]);
    assert_eq!(scene.offers(), None);
}

#[test]
fn lights_ignore_the_shortcut_and_have_no_button() {
    let mut scene = Scene::lights();
    let html = scene.html();
    assert!(html.contains("2 luzes selecionadas"), "{html}");
    assert!(!scene.swallows("g", CTRL));
    assert_eq!(scene.offers(), None);
}
