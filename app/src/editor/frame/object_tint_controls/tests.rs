use daidalos_core::document::Color;

use super::*;
use crate::i18n::Translator;

#[component]
fn Row(tint: ObjectTint) -> Element {
    rsx! { ObjectTintControls { tint, on_change: |_| {} } }
}

fn html(tint: ObjectTint) -> String {
    let mut dom = VirtualDom::new_with_props(Row, RowProps { tint });
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

fn assert_has(html: &str, texts: &[&str]) {
    for text in texts {
        assert!(html.contains(text), "{text}: {html}");
    }
}

#[test]
fn without_tint_the_swatch_is_struck_and_nothing_to_clear() {
    let html = html(ObjectTint::single(None));
    assert_has(
        &html,
        &["Tinta", "style-swatch--untinted", "Intensidade", ">0 %<"],
    );
    assert!(!html.contains("Tirar tinta"), "{html}");
}

#[test]
fn a_tint_shows_the_color_the_strength_and_the_clear_button() {
    let tint = ObjectTint {
        color: Some(Color::rgb(0x4a, 0x7f, 0xd0)),
        mixed_color: false,
        percent: Some(60.0),
        tinted: true,
    };
    let html = html(tint);
    assert_has(
        &html,
        &["background-color: #4a7fd0", ">60 %<", "Tirar tinta"],
    );
    assert!(!html.contains("untinted"), "{html}");
}

#[test]
fn a_mixed_selection_shows_a_dash() {
    let tint = ObjectTint {
        color: None,
        mixed_color: true,
        percent: None,
        tinted: true,
    };
    assert_has(
        &html(tint),
        &["style-swatch--untinted", ">—<", "Tirar tinta"],
    );
}
