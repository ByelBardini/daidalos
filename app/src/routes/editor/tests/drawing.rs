//! O traço das formas na moldura: o gesto vira `AddShape` na camada ativa,
//! com o estilo da próxima forma, e o Ctrl+Z o tira.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use daidalos_core::document::{AreaFill, Color, DocumentName, LayerId, MapDocument, Paint};
use daidalos_core::geometry::{ShapeView, WorldPoint, WorldRect};
use dioxus::core::ElementId;
use dioxus::html::geometry::{ClientPoint, Coordinates, ElementPoint, PagePoint, ScreenPoint};
use dioxus::html::input_data::{MouseButton, MouseButtonSet};
use dioxus::html::{
    Modifiers, PlatformEventData, SerializedHtmlEventConverter, SerializedMouseData,
    set_event_converter,
};
use dioxus::prelude::*;

use super::super::EditorFrame;
use super::map_editing::{press, settle};
use crate::editor::map_editing::MapEditing;
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{Listeners, mount, mouse, rerender, type_text};
use crate::services::IdSource;
use crate::test_support::SequentialIdSource;

/// O documento depois de cada render da moldura.
#[derive(Clone, Default)]
pub(super) struct Snapshot(Rc<RefCell<Option<MapDocument>>>);

impl PartialEq for Snapshot {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Snapshot {
    pub(super) fn keep(&self, document: Option<MapDocument>) {
        self.0.replace(document);
    }

    pub(super) fn document(&self) -> MapDocument {
        self.0.borrow().clone().expect("the frame rendered")
    }

    pub(super) fn shapes(&self) -> Vec<AreaFill> {
        let document = self.0.borrow().clone().expect("the frame rendered");
        let layer = document.layer(LayerId::FIRST).expect("the first layer");
        layer.shapes().to_vec()
    }
}

#[component]
fn WatchedFrame(snapshot: Snapshot) -> Element {
    let editing = use_signal(|| {
        let name = DocumentName::new("Cripta").expect("valid name");
        Some(MapEditing::new(MapDocument::new(name)))
    });
    let document = editing
        .read()
        .as_ref()
        .map(|state| state.document().clone());
    snapshot.0.replace(document);
    rsx! { EditorFrame { path: Vec::new(), editing, overlay: None } }
}

/// A moldura com a `IdSource` e os ouvintes; o documento fica em `Snapshot`.
pub(super) fn watched_frame() -> (VirtualDom, Listeners, Snapshot) {
    watched_frame_with(|_| {})
}

/// A [`watched_frame`] com o que `provide` põe no contexto antes de montar.
pub(super) fn watched_frame_with(
    provide: impl FnOnce(&mut VirtualDom),
) -> (VirtualDom, Listeners, Snapshot) {
    let snapshot = Snapshot::default();
    let props = WatchedFrameProps {
        snapshot: snapshot.clone(),
    };
    let mut dom = VirtualDom::new_with_props(WatchedFrame, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    let ids: Arc<dyn IdSource> = Arc::new(SequentialIdSource::default());
    dom.provide_root_context(ids);
    provide(&mut dom);
    let listeners = mount(&mut dom);
    (dom, listeners, snapshot)
}

/// O botão e as teclas seguradas de um gesto do mouse.
#[derive(Clone, Copy)]
pub(super) struct Hand {
    pub(super) button: MouseButton,
    pub(super) modifiers: Modifiers,
}

impl Hand {
    pub(super) const LEFT: Self = Self {
        button: MouseButton::Primary,
        modifiers: Modifiers::empty(),
    };
    const RIGHT: Self = Self {
        button: MouseButton::Secondary,
        modifiers: Modifiers::empty(),
    };
    const LEFT_WITH_ALT: Self = Self {
        button: MouseButton::Primary,
        modifiers: Modifiers::ALT,
    };
}

/// O evento `name` do mouse em `at` (pixels do viewport); devolve os
/// ouvintes que o render criou.
pub(super) fn pointer(
    dom: &mut VirtualDom,
    target: ElementId,
    hand: Hand,
    (name, at): (&str, (f64, f64)),
) -> Listeners {
    set_event_converter(Box::new(SerializedHtmlEventConverter));
    let coordinates = Coordinates::new(
        ScreenPoint::new(at.0, at.1),
        ClientPoint::new(at.0, at.1),
        ElementPoint::new(at.0, at.1),
        PagePoint::new(at.0, at.1),
    );
    let data = SerializedMouseData::new(
        Some(hand.button),
        MouseButtonSet::default(),
        coordinates,
        hand.modifiers,
    );
    let event = PlatformEventData::new(Box::new(data));
    dom.runtime()
        .handle_event(name, Event::new(Rc::new(event), true), target);
    rerender(dom)
}

/// Desce em `from`, move e sobe em `to`.
pub(super) fn drag(
    dom: &mut VirtualDom,
    viewport: ElementId,
    hand: Hand,
    [from, to]: [(f64, f64); 2],
) {
    pointer(dom, viewport, hand, ("mousedown", from));
    pointer(dom, viewport, hand, ("mousemove", to));
    pointer(dom, viewport, hand, ("mouseup", to));
}

/// Desce e sobe em `at`; devolve os ouvintes dos dois renders.
pub(super) fn click(dom: &mut VirtualDom, viewport: ElementId, at: (f64, f64)) -> Listeners {
    let pressed = pointer(dom, viewport, Hand::LEFT, ("mousedown", at));
    pointer(dom, viewport, Hand::LEFT, ("mouseup", at)).and(pressed)
}

fn no_shapes() -> Vec<AreaFill> {
    Vec::new()
}

/// O botão direito arrasta 70 px: a origem do mundo vai a (−1, −1) da tela.
pub(super) fn pan_one_cell(dom: &mut VirtualDom, viewport: ElementId) {
    drag(dom, viewport, Hand::RIGHT, [(0.0, 0.0), (70.0, 70.0)]);
}

pub(super) fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).expect("finite")
}

#[test]
fn rectangle_drag_adds_the_room_with_the_chosen_fill_and_ctrl_z_takes_it_out() {
    let (mut dom, listeners, snapshot) = watched_frame();
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    let frame = listeners.of("keydown")[0];
    pan_one_cell(&mut dom, viewport);
    let bar = press(&mut dom, frame, "r", Modifiers::empty());
    let swatch = bar.with_attr("aria-label", "Cor do preenchimento: #8a8273");
    mouse(&dom, "click", swatch);
    let popover = rerender(&mut dom);
    type_text(
        &dom,
        popover.with_attr("aria-label", "Cor em hexadecimal"),
        "#4f6f7a",
    );
    dom.render_immediate_to_vec();

    drag(
        &mut dom,
        viewport,
        Hand::LEFT,
        [(140.0, 140.0), (700.0, 560.0)],
    );
    let shapes = snapshot.shapes();
    assert_eq!(shapes.len(), 1, "{shapes:?}");
    let room = WorldRect::from_corners(point(1.0, 1.0), point(9.0, 7.0));
    assert_eq!(
        shapes[0].geometry().shape().expect("a shape").view(),
        ShapeView::Rect(room)
    );
    assert_eq!(
        shapes[0].fill(),
        Some(&Paint::Solid(Color::rgb(0x4f, 0x6f, 0x7a)))
    );
    assert_eq!(shapes[0].stroke(), None);

    press(&mut dom, frame, "z", Modifiers::CONTROL);
    assert_eq!(snapshot.shapes(), no_shapes());
}

#[test]
fn click_without_dragging_adds_nothing_and_the_tool_stays() {
    let (mut dom, listeners, snapshot) = watched_frame();
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    press(
        &mut dom,
        listeners.of("keydown")[0],
        "l",
        Modifiers::empty(),
    );
    click(&mut dom, viewport, (140.0, 140.0));
    assert_eq!(snapshot.shapes(), no_shapes());

    drag(
        &mut dom,
        viewport,
        Hand::LEFT,
        [(70.0, 70.0), (280.0, 210.0)],
    );
    let shapes = snapshot.shapes();
    assert!(
        matches!(
            shapes[0].geometry().shape().expect("a shape").view(),
            ShapeView::Ellipse {
                rx: 1.5,
                ry: 1.0,
                ..
            }
        ),
        "{shapes:?}"
    );
    let html = dioxus_ssr::render(&dom);
    assert!(
        html.contains("aria-label=\"Elipse (L)\" aria-pressed=\"true\""),
        "{html}"
    );
}

#[test]
fn alt_turns_the_snap_off_for_the_drag() {
    let (mut dom, listeners, snapshot) = watched_frame();
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    press(
        &mut dom,
        listeners.of("keydown")[0],
        "r",
        Modifiers::empty(),
    );
    drag(
        &mut dom,
        viewport,
        Hand::LEFT_WITH_ALT,
        [(80.0, 80.0), (220.0, 150.0)],
    );
    let shapes = snapshot.shapes();
    let bounds = match shapes[0].geometry().shape().expect("a shape").view() {
        ShapeView::Rect(bounds) => Some(bounds),
        ShapeView::Ellipse { .. } | ShapeView::Polygon(_) => None,
    };
    let bounds = bounds.expect("the drag is a rectangle");
    assert!((bounds.min().x() - 80.0 / 70.0).abs() < 1e-4, "{bounds:?}");
}

#[test]
fn polygon_closes_on_enter_and_shows_the_preview_while_drawing() {
    let (mut dom, listeners, snapshot) = watched_frame();
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    let frame = listeners.of("keydown")[0];
    press(&mut dom, frame, "p", Modifiers::empty());
    for at in [(70.0, 70.0), (350.0, 70.0), (350.0, 280.0)] {
        click(&mut dom, viewport, at);
    }
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("class=\"draft-path\""), "{html}");
    assert_eq!(snapshot.shapes(), no_shapes());

    press(&mut dom, frame, "Enter", Modifiers::empty());
    let shapes = snapshot.shapes();
    assert!(
        matches!(shapes[0].geometry().shape().expect("a shape").view(), ShapeView::Polygon(points) if points.len() == 3),
        "{shapes:?}"
    );
    assert!(!dioxus_ssr::render(&dom).contains("draft-path"));
}

#[test]
fn polygon_closes_on_the_first_point() {
    let (mut dom, listeners, snapshot) = watched_frame();
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    press(
        &mut dom,
        listeners.of("keydown")[0],
        "p",
        Modifiers::empty(),
    );
    for at in [(70.0, 70.0), (350.0, 70.0), (350.0, 280.0), (74.0, 73.0)] {
        click(&mut dom, viewport, at);
    }
    assert_eq!(snapshot.shapes().len(), 1);
}

#[test]
fn escape_gives_up_the_polygon() {
    let (mut dom, listeners, snapshot) = watched_frame();
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    let frame = listeners.of("keydown")[0];
    press(&mut dom, frame, "p", Modifiers::empty());
    click(&mut dom, viewport, (70.0, 70.0));
    click(&mut dom, viewport, (350.0, 70.0));
    press(&mut dom, frame, "Escape", Modifiers::empty());
    assert!(!dioxus_ssr::render(&dom).contains("draft-path"));
    press(&mut dom, frame, "Enter", Modifiers::empty());
    assert_eq!(snapshot.shapes(), no_shapes());
}

#[tokio::test]
async fn switching_the_tool_gives_up_the_polygon() {
    let (mut dom, listeners, snapshot) = watched_frame();
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    let frame = listeners.of("keydown")[0];
    press(&mut dom, frame, "p", Modifiers::empty());
    settle(&mut dom).await;
    for at in [(70.0, 70.0), (350.0, 70.0), (350.0, 280.0)] {
        click(&mut dom, viewport, at);
    }
    press(&mut dom, frame, "v", Modifiers::empty());
    settle(&mut dom).await;
    assert!(!dioxus_ssr::render(&dom).contains("draft-path"));
    press(&mut dom, frame, "p", Modifiers::empty());
    press(&mut dom, frame, "Enter", Modifiers::empty());
    assert_eq!(snapshot.shapes(), no_shapes());
}

#[test]
fn locked_layer_draws_nothing() {
    let (mut dom, listeners, snapshot) = watched_frame();
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    mouse(
        &dom,
        "click",
        listeners.with_attr("aria-label", "Travar “Chão”"),
    );
    dom.render_immediate_to_vec();
    press(
        &mut dom,
        listeners.of("keydown")[0],
        "r",
        Modifiers::empty(),
    );
    drag(
        &mut dom,
        viewport,
        Hand::LEFT,
        [(140.0, 140.0), (700.0, 560.0)],
    );
    assert_eq!(snapshot.shapes(), no_shapes());
    assert!(!dioxus_ssr::render(&dom).contains("draft-shape"));
}
