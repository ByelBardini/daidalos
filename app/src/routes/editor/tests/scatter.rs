//! O pincel de dispersão na moldura: marcar vários, a prévia do arraste e o
//! `AddObjects` único ao soltar.

use std::rc::Rc;

use daidalos_core::document::{LayerId, PlacedObject};
use daidalos_core::geometry::PixelsPerCell;
use dioxus::core::ElementId;
use dioxus::html::input_data::MouseButton;
use dioxus::html::{
    Modifiers, PlatformEventData, SerializedFormData, SerializedHtmlEventConverter,
    set_event_converter,
};
use dioxus::prelude::*;

use super::drawing::{Hand, Snapshot, pan_one_cell, point, pointer, watched_frame};
use super::map_editing::{frame_after, press};
use crate::editor::camera::Camera;
use crate::routes::library::fixtures::dom_events::{
    Listeners, mount, mouse, press_with, rerender, type_text,
};

mod sets;

const EMPTY_HINT: &str = "Escolha um ou mais objetos no painel para espalhar";

struct Scene {
    dom: VirtualDom,
    frame: ElementId,
    viewport: ElementId,
    snapshot: Snapshot,
    tool: Listeners,
}

/// A camada de Objetos ativa, a Dispersão e a origem em (−1, −1) da tela.
fn scene() -> Scene {
    scene_over(watched_frame())
}

fn scene_over((mut dom, listeners, snapshot): (VirtualDom, Listeners, Snapshot)) -> Scene {
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    let frame = listeners.of("keydown")[0];
    pan_one_cell(&mut dom, viewport);
    mouse(&dom, "click", listeners.with_attr("title", "Objetos"));
    rerender(&mut dom);
    let tool = press(&mut dom, frame, "s", Modifiers::empty());
    Scene {
        dom,
        frame,
        viewport,
        snapshot,
        tool,
    }
}

impl Scene {
    /// Barril e Caixote marcados.
    fn marked() -> Self {
        let mut scene = scene();
        scene.pick("Barril");
        scene.pick("Caixote");
        scene
    }

    fn pick(&mut self, name: &str) {
        mouse(&self.dom, "click", self.tool.with_attr("title", name));
        rerender(&mut self.dom);
    }

    fn mouse_at(&mut self, name: &str, at: (f64, f64)) {
        pointer(&mut self.dom, self.viewport, Hand::LEFT, (name, at));
    }

    /// De (1, 1) a (4, 1) no mundo, sem soltar.
    fn paint(&mut self) {
        self.mouse_at("mousedown", (140.0, 140.0));
        self.mouse_at("mousemove", (350.0, 140.0));
    }

    fn release(&mut self) {
        self.mouse_at("mouseup", (350.0, 140.0));
    }

    fn objects(&self) -> Vec<PlacedObject> {
        let document = self.snapshot.document();
        let layer = document.layer(LayerId::THIRD).expect("the objects layer");
        layer.objects().to_vec()
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    fn previewed(&self) -> usize {
        self.html().matches("href=\"#draft-obj-").count()
    }
}

#[test]
fn the_tool_shows_panel_bar_with_defaults_and_the_empty_reason() {
    let html = scene().html();
    for text in [
        "class=\"objects-panel\"",
        "aria-label=\"Dispersão (S)\" aria-pressed=\"true\"",
        r#"aria-label="Raio: valor" value="1,5""#,
        r#"aria-label="Densidade: valor" value="3""#,
        r#"aria-label="Escala mínima: valor" value="60""#,
        r#"aria-label="Escala máxima: valor" value="110""#,
        "data-checked=\"true\"",
        EMPTY_HINT,
    ] {
        assert!(html.contains(text), "{text}: {html}");
    }
}

#[test]
fn the_panel_marks_and_unmarks_several() {
    let mut scene = Scene::marked();
    let html = scene.html();
    assert_eq!(
        html.matches("aria-pressed=\"true\"><img").count(),
        2,
        "{html}"
    );
    assert!(!html.contains(EMPTY_HINT), "{html}");
    assert!(
        html.contains("Arraste para espalhar · clique nos objetos do painel para somar ou tirar · Shift+roda muda o raio"),
        "{html}"
    );
    scene.pick("Barril");
    let html = scene.html();
    assert_eq!(
        html.matches("aria-pressed=\"true\"><img").count(),
        1,
        "{html}"
    );
}

#[test]
fn the_drag_previews_what_the_release_creates_and_one_ctrl_z_takes_it_all() {
    let mut scene = Scene::marked();
    scene.paint();
    assert_eq!(scene.objects(), Vec::new());
    let preview = scene.html();
    assert_eq!(scene.previewed(), 9, "{preview}");

    scene.release();
    let objects = scene.objects();
    assert_eq!(objects.len(), 9);
    assert_eq!(scene.previewed(), 0);
    let camera = Camera::new(point(-1.0, -1.0), PixelsPerCell::DEFAULT);
    for object in &objects {
        let at = camera.world_to_screen(object.position).expect("on screen");
        let placed = format!(
            "translate({} {}) rotate({})",
            at.x(),
            at.y(),
            object.rotation.degrees()
        );
        assert!(preview.contains(&placed), "{placed}: {preview}");
    }

    press(&mut scene.dom, scene.frame, "z", Modifiers::CONTROL);
    assert_eq!(scene.objects(), Vec::new());
}

#[test]
fn the_circle_follows_the_cursor_with_the_radius_of_the_bar() {
    let mut scene = scene();
    scene.mouse_at("mousemove", (140.0, 140.0));
    let html = scene.html();
    assert!(
        html.contains("class=\"draft-brush\" cx=\"140\" cy=\"140\" r=\"105\""),
        "{html}"
    );
    type_text(&scene.dom, scene.tool.with_attr("aria-label", "Raio"), "2");
    rerender(&mut scene.dom);
    assert!(scene.html().contains("r=\"140\""), "{}", scene.html());
}

#[test]
fn without_a_marked_object_the_drag_does_nothing() {
    let mut scene = scene();
    scene.paint();
    assert_eq!(scene.previewed(), 0);
    scene.release();
    assert_eq!(scene.objects(), Vec::new());
}

#[test]
fn leaving_the_viewport_gives_up() {
    let mut scene = Scene::marked();
    scene.paint();
    scene.mouse_at("mouseleave", (0.0, 0.0));
    assert_eq!(scene.previewed(), 0);
    scene.release();
    assert_eq!(scene.objects(), Vec::new());
}

#[test]
fn escape_cancels_the_drag() {
    let mut scene = Scene::marked();
    scene.paint();
    press_with(&scene.dom, scene.frame, Key::Escape, Modifiers::empty());
    rerender(&mut scene.dom);
    assert_eq!(scene.previewed(), 0);
    scene.release();
    assert_eq!(scene.objects(), Vec::new());
}

#[test]
fn changing_the_tool_cancels_the_drag() {
    let mut scene = Scene::marked();
    scene.paint();
    press(&mut scene.dom, scene.frame, "v", Modifiers::empty());
    scene.dom.process_events();
    rerender(&mut scene.dom);
    press(&mut scene.dom, scene.frame, "s", Modifiers::empty());
    scene.release();
    assert_eq!(scene.objects(), Vec::new());
}

#[test]
fn the_right_button_does_not_scatter() {
    let mut scene = Scene::marked();
    let right = Hand {
        button: MouseButton::Secondary,
        modifiers: Modifiers::empty(),
    };
    for name in ["mousedown", "mouseup"] {
        pointer(
            &mut scene.dom,
            scene.viewport,
            right,
            (name, (140.0, 140.0)),
        );
    }
    assert_eq!(scene.objects(), Vec::new());
}

#[test]
fn a_locked_layer_disables_the_tool() {
    let lock = daidalos_core::commands::EditCommand::SetLayerLocked {
        id: LayerId::FIRST,
        locked: true,
    };
    let mut dom = frame_after(vec![lock]);
    let frame = mount(&mut dom).of("keydown")[0];
    press(&mut dom, frame, "s", Modifiers::empty());
    let html = dioxus_ssr::render(&dom);
    assert!(
        html.contains("aria-label=\"Dispersão (S)\" aria-pressed=\"true\" disabled"),
        "{html}"
    );
    assert!(!html.contains("objects-panel"), "{html}");
    assert!(!html.contains("aria-label=\"Raio\""), "{html}");
}

#[test]
fn the_bar_changes_density_scale_and_turn_of_what_is_created() {
    let mut scene = Scene::marked();
    for (name, value) in [("Densidade", "1"), ("Escala máxima", "60")] {
        type_text(&scene.dom, scene.tool.with_attr("aria-label", name), value);
        rerender(&mut scene.dom);
    }
    // Os atributos fixos da caixa não saem nos ouvintes: o `change` vai a quem
    // o escuta (a caixa e o seletor de tema, que ignora o valor).
    for listener in scene.tool.of("change") {
        change(&scene.dom, listener, "false");
    }
    rerender(&mut scene.dom);
    scene.paint();
    scene.release();

    let objects = scene.objects();
    assert_eq!(objects.len(), 3, "{objects:?}");
    for object in objects {
        assert_eq!((object.scale.get(), object.rotation.degrees()), (0.6, 0.0));
    }
}

fn change(dom: &VirtualDom, target: ElementId, value: &str) {
    set_event_converter(Box::new(SerializedHtmlEventConverter));
    let data = SerializedFormData::new(value.to_owned(), Vec::new());
    let event = PlatformEventData::new(Box::new(data));
    dom.runtime()
        .handle_event("change", Event::new(Rc::new(event), true), target);
}
