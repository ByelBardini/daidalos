use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::editor::frame::MAP_PALETTE;
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{Listeners, mount, mouse, rerender, type_text};

/// O último estilo, depois da mudança recebida.
#[derive(Clone, Default)]
struct Seen(Rc<RefCell<Option<ShapeStyle>>>);

impl PartialEq for Seen {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Seen {
    fn style(&self) -> Option<ShapeStyle> {
        *self.0.borrow()
    }
}

/// A barra com o estilo num sinal, como na tela.
#[component]
fn Styled(start: ShapeStyle, mixed: MixedStyle, seen: Seen) -> Element {
    let mut style = use_signal(move || start);
    rsx! {
        StyleBar {
            style: style(),
            mixed,
            on_change: move |edit| {
                let next = style().edited(edit);
                seen.0.replace(Some(next));
                style.set(next);
            },
        }
    }
}

fn bar_with(start: ShapeStyle, mixed: MixedStyle) -> (VirtualDom, Listeners, Seen) {
    let seen = Seen::default();
    let props = StyledProps {
        start,
        mixed,
        seen: seen.clone(),
    };
    let mut dom = VirtualDom::new_with_props(Styled, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    let listeners = mount(&mut dom);
    (dom, listeners, seen)
}

fn outlined() -> ShapeStyle {
    ShapeStyle {
        outline_on: true,
        ..ShapeStyle::default()
    }
}

fn bar() -> (VirtualDom, Listeners, Seen) {
    bar_with(ShapeStyle::default(), MixedStyle::default())
}

fn button<'html>(html: &'html str, label: &str) -> &'html str {
    html.split("<button")
        .find(|piece| piece.contains(&format!("aria-label=\"{label}\"")))
        .expect("the button is rendered")
}

#[test]
fn default_shows_the_fill_swatch_and_only_the_outline_switch() {
    let (dom, _, _) = bar();
    let html = dioxus_ssr::render(&dom);
    assert!(
        html.contains("role=\"toolbar\" aria-label=\"Estilo da forma\""),
        "{html}"
    );
    assert!(!html.contains("style-bar__title"), "{html}");
    assert!(
        button(&html, "Preenchimento").contains("aria-checked=\"true\""),
        "{html}"
    );
    assert!(
        button(&html, "Contorno").contains("aria-checked=\"false\""),
        "{html}"
    );
    assert!(
        html.contains("aria-label=\"Cor do preenchimento: #8a8273\""),
        "{html}"
    );
    assert!(!html.contains("Cor do contorno"), "{html}");
    assert!(!html.contains("role=\"radiogroup\""), "{html}");
    assert!(!html.contains("type=\"number\""), "{html}");
    assert!(!html.contains("role=\"dialog\""), "{html}");
}

#[test]
fn a_title_is_shown_only_when_given() {
    let mut dom = VirtualDom::new(|| {
        rsx! {
            StyleBar { title: "2 formas selecionadas", style: ShapeStyle::default(), on_change: |_| {} }
        }
    });
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains(">2 formas selecionadas</span>"), "{html}");
}

#[test]
fn fill_and_outline_can_both_be_switched_off_and_hide_their_controls() {
    let (mut dom, listeners, seen) = bar();
    mouse(
        &dom,
        "click",
        listeners.with_attr("aria-label", "Preenchimento"),
    );
    dom.render_immediate_to_vec();
    let style = seen.style().expect("the switch changed the style");
    assert_eq!((style.fill_color(), style.stroke()), (None, None));
    let html = dioxus_ssr::render(&dom);
    assert!(
        button(&html, "Preenchimento").contains("aria-checked=\"false\""),
        "{html}"
    );
    assert!(!html.contains("style-swatch"), "{html}");
}

#[test]
fn switching_the_outline_on_shows_its_swatch_and_the_widths() {
    let (mut dom, listeners, _) = bar();
    mouse(&dom, "click", listeners.with_attr("aria-label", "Contorno"));
    dom.render_immediate_to_vec();
    let html = dioxus_ssr::render(&dom);
    assert!(
        html.contains("aria-label=\"Cor do contorno: #5b564d\""),
        "{html}"
    );
    assert!(
        button(&html, "Média").contains("aria-checked=\"true\""),
        "{html}"
    );
}

#[test]
fn width_option_sets_the_outline_width() {
    let (mut dom, listeners, seen) = bar_with(outlined(), MixedStyle::default());
    mouse(&dom, "click", listeners.with_attr("aria-label", "Grossa"));
    dom.render_immediate_to_vec();
    let stroke = seen.style().and_then(|style| style.stroke());
    assert_eq!(stroke.map(|stroke| stroke.width.get()), Some(0.25));
    let html = dioxus_ssr::render(&dom);
    assert!(
        button(&html, "Grossa").contains("aria-checked=\"true\""),
        "{html}"
    );
    assert!(
        button(&html, "Média").contains("aria-checked=\"false\""),
        "{html}"
    );
}

#[test]
fn swatch_opens_the_picker_below_it_and_a_pick_reaches_the_style() {
    let (mut dom, listeners, seen) = bar_with(outlined(), MixedStyle::default());
    let swatch = listeners.with_attr("aria-label", "Cor do contorno: #5b564d");
    mouse(&dom, "click", swatch);
    let opened = rerender(&mut dom);
    let html = dioxus_ssr::render(&dom);
    assert!(
        html.contains("role=\"dialog\" aria-label=\"Cor do contorno\""),
        "{html}"
    );
    type_text(
        &dom,
        opened.with_attr("aria-label", "Cor em hexadecimal"),
        "#a0503a",
    );
    dom.render_immediate_to_vec();
    let stroke = seen.style().and_then(|style| style.stroke());
    assert_eq!(stroke.map(|stroke| stroke.color), Some(MAP_PALETTE[7].0));
}

#[test]
fn clicking_the_open_swatch_again_closes_the_picker() {
    let (mut dom, listeners, _) = bar();
    let swatch = listeners.with_attr("aria-label", "Cor do preenchimento: #8a8273");
    mouse(&dom, "click", swatch);
    dom.render_immediate_to_vec();
    mouse(&dom, "click", swatch);
    dom.render_immediate_to_vec();
    assert!(!dioxus_ssr::render(&dom).contains("role=\"dialog\""));
}

#[test]
fn switching_a_part_off_and_on_does_not_reopen_its_picker() {
    let (mut dom, listeners, _) = bar();
    mouse(
        &dom,
        "click",
        listeners.with_attr("aria-label", "Cor do preenchimento: #8a8273"),
    );
    dom.render_immediate_to_vec();
    let fill = listeners.with_attr("aria-label", "Preenchimento");
    mouse(&dom, "click", fill);
    dom.render_immediate_to_vec();
    mouse(&dom, "click", fill);
    dom.render_immediate_to_vec();
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("style-swatch"), "{html}");
    assert!(!html.contains("role=\"dialog\""), "{html}");
}

#[test]
fn mixed_parts_show_a_striped_swatch_and_no_width() {
    let mixed = MixedStyle {
        fill: true,
        outline: true,
    };
    let (dom, _, _) = bar_with(outlined(), mixed);
    let html = dioxus_ssr::render(&dom);
    assert!(
        html.contains("aria-label=\"Cor do preenchimento: várias\""),
        "{html}"
    );
    assert_eq!(html.matches("style-swatch--mixed").count(), 2, "{html}");
    assert!(
        !button(&html, "Média").contains("aria-checked=\"true\""),
        "{html}"
    );
}
