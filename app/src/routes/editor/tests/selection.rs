//! A ferramenta Selecionar na moldura: clique, Shift e caixa, mover e
//! redimensionar viram um comando só (um Ctrl+Z), Del apaga, Esc limpa e a
//! barra de estilo da seleção repinta as selecionadas.

use daidalos_core::document::{AreaFill, Color, Paint};
use daidalos_core::geometry::{ShapeView, WorldRect};
use dioxus::core::ElementId;
use dioxus::html::Modifiers;
use dioxus::html::input_data::MouseButton;
use dioxus::prelude::*;

use super::drawing::{Hand, Snapshot, click, drag, pan_one_cell, point, pointer, watched_frame};
use super::map_editing::press;
use crate::routes::library::fixtures::dom_events::{Listeners, mouse, rerender, type_text};

const SHIFT_LEFT: Hand = Hand {
    button: MouseButton::Primary,
    modifiers: Modifiers::SHIFT,
};

/// A moldura a 70 px com a origem do mundo em (−1, −1) da tela, com a sala
/// `(1,1)-(9,7)` e o nicho `(10,1)-(12,3)` traçados e a Selecionar ativa.
fn two_rooms() -> (VirtualDom, Listeners, Snapshot) {
    let (mut dom, listeners, snapshot) = watched_frame();
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    let frame = listeners.of("keydown")[0];
    pan_one_cell(&mut dom, viewport);
    press(&mut dom, frame, "r", Modifiers::empty());
    drag(
        &mut dom,
        viewport,
        Hand::LEFT,
        [(140.0, 140.0), (700.0, 560.0)],
    );
    drag(
        &mut dom,
        viewport,
        Hand::LEFT,
        [(770.0, 140.0), (910.0, 280.0)],
    );
    press(&mut dom, frame, "v", Modifiers::empty());
    (dom, listeners, snapshot)
}

fn viewport(listeners: &Listeners) -> ElementId {
    listeners.with_attr("aria-label", "Viewport do mapa")
}

fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> WorldRect {
    WorldRect::from_corners(point(x0, y0), point(x1, y1))
}

fn boxes(shapes: &[AreaFill]) -> Vec<WorldRect> {
    shapes
        .iter()
        .map(
            |shape| match shape.geometry().shape().expect("a shape").view() {
                ShapeView::Rect(bounds) => bounds,
                ShapeView::Ellipse { .. } | ShapeView::Polygon(_) => shape.bounds(),
            },
        )
        .collect()
}

/// Clica na sala e soma o nicho com Shift; devolve os ouvintes de todos os
/// renders (a barra de estilo nasce no primeiro clique).
fn select_both(dom: &mut VirtualDom, listeners: &Listeners) -> Listeners {
    let target = viewport(listeners);
    let first = click(dom, target, (420.0, 350.0));
    let pressed = pointer(dom, target, SHIFT_LEFT, ("mousedown", (840.0, 210.0)));
    pointer(dom, target, SHIFT_LEFT, ("mouseup", (840.0, 210.0)))
        .and(pressed)
        .and(first)
}

#[test]
fn moving_two_shapes_with_snap_is_one_step_of_undo() {
    let (mut dom, listeners, snapshot) = two_rooms();
    select_both(&mut dom, &listeners);
    assert!(
        dioxus_ssr::render(&dom).contains("2 formas selecionadas"),
        "the panel counts the selection"
    );
    // (5, 4) → (6,3; 4,1): com snap, o deslocamento vira (1,5; 0).
    drag(
        &mut dom,
        viewport(&listeners),
        Hand::LEFT,
        [(420.0, 350.0), (511.0, 357.0)],
    );
    assert_eq!(
        boxes(&snapshot.shapes()),
        vec![rect(2.5, 1.0, 10.5, 7.0), rect(11.5, 1.0, 13.5, 3.0)]
    );

    press(
        &mut dom,
        listeners.of("keydown")[0],
        "z",
        Modifiers::CONTROL,
    );
    assert_eq!(
        boxes(&snapshot.shapes()),
        vec![rect(1.0, 1.0, 9.0, 7.0), rect(10.0, 1.0, 12.0, 3.0)]
    );
}

#[test]
fn corner_handle_resizes_the_selection() {
    let (mut dom, listeners, snapshot) = two_rooms();
    click(&mut dom, viewport(&listeners), (420.0, 350.0));
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("1 forma selecionada"), "{html}");
    assert!(
        html.contains("Arraste uma alça para redimensionar · Shift soma à seleção · Del apaga"),
        "{html}"
    );
    drag(
        &mut dom,
        viewport(&listeners),
        Hand::LEFT,
        [(702.0, 558.0), (980.0, 560.0)],
    );
    assert_eq!(boxes(&snapshot.shapes())[0], rect(1.0, 1.0, 13.0, 7.0));
}

#[test]
fn box_selection_picks_what_it_touches_and_delete_removes_it() {
    let (mut dom, listeners, snapshot) = two_rooms();
    drag(
        &mut dom,
        viewport(&listeners),
        Hand::LEFT,
        [(35.0, 35.0), (210.0, 210.0)],
    );
    assert!(dioxus_ssr::render(&dom).contains("1 forma selecionada"));
    press(
        &mut dom,
        listeners.of("keydown")[0],
        "Delete",
        Modifiers::empty(),
    );
    assert_eq!(boxes(&snapshot.shapes()), vec![rect(10.0, 1.0, 12.0, 3.0)]);
}

#[test]
fn escape_clears_the_selection_and_its_style_bar() {
    let (mut dom, listeners, snapshot) = two_rooms();
    click(&mut dom, viewport(&listeners), (420.0, 350.0));
    press(
        &mut dom,
        listeners.of("keydown")[0],
        "Escape",
        Modifiers::empty(),
    );
    let html = dioxus_ssr::render(&dom);
    assert!(!html.contains("selecionada"), "{html}");
    assert!(!html.contains("Estilo da forma"), "{html}");
    press(
        &mut dom,
        listeners.of("keydown")[0],
        "Delete",
        Modifiers::empty(),
    );
    assert_eq!(snapshot.shapes().len(), 2);
}

#[test]
fn style_bar_repaints_the_selected_shapes_in_one_step() {
    let (mut dom, listeners, snapshot) = two_rooms();
    let bar = select_both(&mut dom, &listeners);
    mouse(
        &dom,
        "click",
        bar.with_attr("aria-label", "Cor do preenchimento: #8a8273"),
    );
    let popover = rerender(&mut dom);
    type_text(
        &dom,
        popover.with_attr("aria-label", "Cor em hexadecimal"),
        "#a0503a",
    );
    dom.render_immediate_to_vec();
    let brick = Some(Paint::Solid(Color::rgb(0xa0, 0x50, 0x3a)));
    let fills: Vec<Option<Paint>> = snapshot
        .shapes()
        .iter()
        .map(|shape| shape.fill().cloned())
        .collect();
    assert_eq!(fills, vec![brick.clone(), brick.clone()]);

    press(
        &mut dom,
        listeners.of("keydown")[0],
        "z",
        Modifiers::CONTROL,
    );
    let fills: Vec<Option<Paint>> = snapshot
        .shapes()
        .iter()
        .map(|shape| shape.fill().cloned())
        .collect();
    assert!(fills.iter().all(|fill| *fill != brick), "{fills:?}");
}

#[test]
fn locked_layer_selects_nothing() {
    let (mut dom, listeners, _) = two_rooms();
    mouse(
        &dom,
        "click",
        listeners.with_attr("aria-label", "Travar “Chão”"),
    );
    dom.render_immediate_to_vec();
    click(&mut dom, viewport(&listeners), (420.0, 350.0));
    let html = dioxus_ssr::render(&dom);
    assert!(!html.contains("selecionada"), "{html}");
    assert!(!html.contains("selection-box"), "{html}");
}
