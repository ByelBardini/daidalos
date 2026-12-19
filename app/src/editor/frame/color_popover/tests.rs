use std::cell::RefCell;
use std::rc::Rc;

use dioxus::core::ElementId;
use dioxus::html::geometry::{ClientPoint, Coordinates, ElementPoint, PagePoint, ScreenPoint};
use dioxus::html::input_data::{MouseButton, MouseButtonSet};
use dioxus::html::{
    Modifiers, PlatformEventData, SerializedHtmlEventConverter, SerializedMouseData,
    set_event_converter,
};

use daidalos_core::document::{Rotation, TextureId, TextureOffset, TextureRef, TextureScale};

use super::*;
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{
    Listeners, mount, mouse, press_with, rerender, type_text,
};
use crate::services::TexturePack;

const STONE: Color = MAP_PALETTE[0].0;

/// O que o popover entregou: as cores escolhidas e quantas vezes fechou.
#[derive(Clone, Default)]
struct Outcome {
    picks: Rc<RefCell<Vec<Color>>>,
    closes: Rc<RefCell<u32>>,
}

impl PartialEq for Outcome {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.picks, &other.picks)
    }
}

impl Outcome {
    fn last_pick(&self) -> Option<Color> {
        self.picks.borrow().last().copied()
    }
}

#[component]
fn Opened(color: Color, mixed: bool, outcome: Outcome) -> Element {
    let (picks, closes) = (outcome.picks.clone(), outcome.closes);
    rsx! {
        ColorPopover {
            label: "Cor do preenchimento",
            color,
            mixed,
            on_pick: move |color| picks.borrow_mut().push(color),
            on_close: move |()| *closes.borrow_mut() += 1,
        }
    }
}

fn opened_with(color: Color, mixed: bool) -> (VirtualDom, Listeners, Outcome) {
    let outcome = Outcome::default();
    let props = OpenedProps {
        color,
        mixed,
        outcome: outcome.clone(),
    };
    let mut dom = VirtualDom::new_with_props(Opened, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    let listeners = mount(&mut dom);
    (dom, listeners, outcome)
}

fn opened() -> (VirtualDom, Listeners, Outcome) {
    opened_with(STONE, false)
}

fn preset<'html>(html: &'html str, name: &str) -> &'html str {
    html.split("<button")
        .find(|piece| piece.contains(&format!("aria-label=\"{name}\"")))
        .expect("the preset is rendered")
}

/// Um evento de mouse com o botão esquerdo segurado (`held`) ou não, em
/// `client` (janela) e `inside` (no elemento).
fn pointer(
    dom: &mut VirtualDom,
    target: ElementId,
    (name, held): (&str, bool),
    (client, inside): ((f64, f64), (f64, f64)),
) -> Listeners {
    set_event_converter(Box::new(SerializedHtmlEventConverter));
    let coordinates = Coordinates::new(
        ScreenPoint::new(client.0, client.1),
        ClientPoint::new(client.0, client.1),
        ElementPoint::new(inside.0, inside.1),
        PagePoint::new(client.0, client.1),
    );
    let buttons = if held {
        MouseButtonSet::only(MouseButton::Primary)
    } else {
        MouseButtonSet::empty()
    };
    let data = SerializedMouseData::new(
        Some(MouseButton::Primary),
        buttons,
        coordinates,
        Modifiers::empty(),
    );
    let event = PlatformEventData::new(Box::new(data));
    dom.runtime()
        .handle_event(name, Event::new(Rc::new(event), true), target);
    rerender(dom)
}

/// Aperta o quadrado no canto de cima à esquerda (o branco), com o quadrado
/// em (100, 50) da janela; devolve a camada do arraste.
fn grab_square_corner(dom: &mut VirtualDom, listeners: &Listeners) -> ElementId {
    let square = listeners.with_attr("aria-label", "Saturação e brilho");
    let started = pointer(
        dom,
        square,
        ("mousedown", true),
        ((100.0, 50.0), (0.0, 0.0)),
    );
    started.of("mouseup")[0]
}

#[test]
fn opens_with_the_color_hex_and_its_preset_marked() {
    let (dom, _, _) = opened();
    let html = dioxus_ssr::render(&dom);
    assert!(
        html.contains("role=\"dialog\" aria-label=\"Cor do preenchimento\""),
        "{html}"
    );
    assert!(html.contains("value=\"#8a8273\""), "{html}");
    assert!(
        preset(&html, "Pedra").contains("aria-pressed=\"true\""),
        "{html}"
    );
    assert!(
        preset(&html, "Tijolo").contains("aria-pressed=\"false\""),
        "{html}"
    );
    assert_eq!(
        html.matches("class=\"color-popover__preset\"").count(),
        8,
        "{html}"
    );
}

#[test]
fn preset_click_picks_it_at_once_and_the_hex_follows() {
    let (mut dom, listeners, outcome) = opened();
    mouse(&dom, "click", listeners.with_attr("aria-label", "Tijolo"));
    dom.render_immediate_to_vec();
    let brick = MAP_PALETTE[7].0;
    assert_eq!(outcome.last_pick(), Some(brick));
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("value=\"#a0503a\""), "{html}");
    assert!(
        preset(&html, "Tijolo").contains("aria-pressed=\"true\""),
        "{html}"
    );
}

#[test]
fn short_hex_marks_the_field_and_picks_nothing() {
    let (mut dom, listeners, outcome) = opened();
    let field = listeners.with_attr("aria-label", "Cor em hexadecimal");
    type_text(&dom, field, "#12");
    dom.render_immediate_to_vec();
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("aria-invalid=\"true\""), "{html}");
    assert!(html.contains("Use #rrggbb, como #8a8273."), "{html}");
    assert_eq!(outcome.last_pick(), None);
    type_text(&dom, field, "#4f6f7a");
    dom.render_immediate_to_vec();
    assert_eq!(outcome.last_pick(), Some(Color::rgb(0x4f, 0x6f, 0x7a)));
}

#[test]
fn dragging_past_the_square_corner_picks_black_on_release() {
    let (mut dom, listeners, outcome) = opened();
    let capture = grab_square_corner(&mut dom, &listeners);
    assert_eq!(outcome.last_pick(), None, "the press only previews");
    pointer(
        &mut dom,
        capture,
        ("mousemove", true),
        ((400.0, 300.0), (0.0, 0.0)),
    );
    assert!(dioxus_ssr::render(&dom).contains("value=\"#000000\""));
    pointer(
        &mut dom,
        capture,
        ("mouseup", false),
        ((400.0, 300.0), (0.0, 0.0)),
    );
    assert_eq!(outcome.last_pick(), Some(Color::rgb(0, 0, 0)));
    assert!(!dioxus_ssr::render(&dom).contains("color-popover__capture"));
}

#[test]
fn pressing_the_square_corner_previews_white() {
    let (mut dom, listeners, _) = opened();
    grab_square_corner(&mut dom, &listeners);
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("value=\"#ffffff\""), "{html}");
    assert!(html.contains("color-popover__capture"), "{html}");
}

#[test]
fn moving_after_the_button_was_released_outside_ends_the_drag() {
    let (mut dom, listeners, outcome) = opened();
    let capture = grab_square_corner(&mut dom, &listeners);
    pointer(
        &mut dom,
        capture,
        ("mousemove", false),
        ((120.0, 60.0), (0.0, 0.0)),
    );
    assert_eq!(outcome.last_pick(), Some(Color::rgb(255, 255, 255)));
    assert!(!dioxus_ssr::render(&dom).contains("color-popover__capture"));
}

#[test]
fn hue_bar_moves_only_the_hue() {
    let (mut dom, listeners, outcome) = opened_with(Color::rgb(255, 0, 0), false);
    let hue = listeners.with_attr("aria-label", "Matiz");
    let capture = pointer(
        &mut dom,
        hue,
        ("mousedown", true),
        ((10.0, 10.0), (0.0, 0.0)),
    )
    .of("mouseup")[0];
    let third = TRACK_WIDTH / 3.0;
    pointer(
        &mut dom,
        capture,
        ("mouseup", false),
        ((10.0 + third, 10.0), (0.0, 0.0)),
    );
    assert_eq!(outcome.last_pick(), Some(Color::rgb(0, 255, 0)));
}

#[test]
fn escape_closes() {
    let (mut dom, listeners, outcome) = opened();
    let dialog = listeners.of("keydown")[0];
    press_with(&dom, dialog, Key::Escape, Modifiers::empty());
    dom.render_immediate_to_vec();
    assert_eq!(*outcome.closes.borrow(), 1);
}

#[test]
fn mousedown_outside_closes() {
    let (mut dom, listeners, outcome) = opened();
    let outside = listeners.with_attr("aria-hidden", "true");
    mouse(&dom, "mousedown", outside);
    dom.render_immediate_to_vec();
    assert_eq!(*outcome.closes.borrow(), 1);
}

#[test]
fn mixed_color_starts_with_an_empty_hex_and_no_preset() {
    let (dom, _, _) = opened_with(STONE, true);
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("value=\"\" placeholder=\"várias\""), "{html}");
    assert!(!html.contains("aria-pressed=\"true\""), "{html}");
}

/// O que o popover com abas entregou: as pinturas de textura e as cores.
#[derive(Clone, Default)]
struct Painted(Rc<RefCell<Vec<Paint>>>);

impl PartialEq for Painted {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[component]
fn Tabbed(paint: Paint, mixed: bool, outcome: Outcome, painted: Painted) -> Element {
    let (picks, closes, textures) = (outcome.picks.clone(), outcome.closes, painted.0);
    rsx! {
        ColorPopover {
            label: "Cor do preenchimento",
            color: paint.fallback_color(),
            mixed,
            paint: Some(paint),
            on_paint: move |picked| textures.borrow_mut().push(picked),
            on_pick: move |color| picks.borrow_mut().push(color),
            on_close: move |()| *closes.borrow_mut() += 1,
        }
    }
}

fn tabbed(paint: Paint, mixed: bool) -> (VirtualDom, Listeners, Outcome, Painted) {
    let (outcome, painted) = (Outcome::default(), Painted::default());
    let props = TabbedProps {
        paint,
        mixed,
        outcome: outcome.clone(),
        painted: painted.clone(),
    };
    let mut dom = VirtualDom::new_with_props(Tabbed, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    let listeners = mount(&mut dom);
    (dom, listeners, outcome, painted)
}

fn pedra_lisa() -> Paint {
    let texture = TexturePack::find("pedra-lisa").expect("the pack has it");
    Paint::Texture {
        texture: TextureRef::Builtin {
            id: TextureId::new(texture.id).expect("valid id"),
        },
        scale: TextureScale::DEFAULT,
        fallback: texture.fallback,
        rotation: Rotation::default(),
        offset: TextureOffset::default(),
    }
}

#[test]
fn without_a_paint_the_popover_has_no_tabs() {
    let (dom, _, _) = opened();
    let html = dioxus_ssr::render(&dom);
    assert!(!html.contains("paint-tabs"), "{html}");
    assert!(!html.contains("texture-popover"), "{html}");
}

#[test]
fn a_solid_paint_opens_on_the_color_tab() {
    let (dom, _, _, _) = tabbed(Paint::Solid(STONE), false);
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("role=\"tablist\""), "{html}");
    assert!(html.contains("value=\"#8a8273\""), "{html}");
    assert!(!html.contains("Pacote inicial"), "{html}");
}

#[test]
fn a_texture_opens_on_the_texture_tab_with_its_swatch_marked() {
    let (dom, _, _, _) = tabbed(pedra_lisa(), false);
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("color-popover texture-popover"), "{html}");
    assert!(html.contains("Pacote inicial"), "{html}");
    assert!(!html.contains("Cor em hexadecimal"), "{html}");
    assert!(
        preset(&html, "Pedra lisa").contains("aria-pressed=\"true\""),
        "{html}"
    );
}

#[test]
fn a_mixed_selection_opens_on_color_and_marks_no_texture() {
    let (mut dom, listeners, _, _) = tabbed(pedra_lisa(), true);
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("value=\"\" placeholder=\"várias\""), "{html}");
    mouse(&dom, "click", listeners.with_attr("aria-selected", "false"));
    dom.render_immediate_to_vec();
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("Pacote inicial"), "{html}");
    assert!(!html.contains("aria-pressed=\"true\""), "{html}");
}

#[test]
fn switching_tabs_keeps_each_choice_going_to_its_own_handler() {
    let (mut dom, listeners, outcome, painted) = tabbed(Paint::Solid(STONE), false);
    mouse(&dom, "click", listeners.with_attr("aria-selected", "false"));
    let on_texture = rerender(&mut dom);
    mouse(
        &dom,
        "click",
        on_texture.with_attr("aria-label", "Pedra lisa"),
    );
    rerender(&mut dom);
    assert_eq!(painted.0.borrow().last(), Some(&pedra_lisa()));
    assert_eq!(outcome.last_pick(), None, "a texture is not a color pick");
    mouse(
        &dom,
        "click",
        on_texture.with_attr("aria-selected", "false"),
    );
    let on_color = rerender(&mut dom);
    mouse(&dom, "click", on_color.with_attr("aria-label", "Tijolo"));
    rerender(&mut dom);
    assert_eq!(outcome.last_pick(), Some(MAP_PALETTE[7].0));
}

#[test]
fn escape_closes_from_the_texture_tab_too() {
    let (mut dom, listeners, outcome, _) = tabbed(pedra_lisa(), false);
    let dialog = listeners.of("keydown")[0];
    press_with(&dom, dialog, Key::Escape, Modifiers::empty());
    dom.render_immediate_to_vec();
    assert_eq!(*outcome.closes.borrow(), 1);
}
