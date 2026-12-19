//! As ferramentas de pintura na moldura: atalho, barra, dica do rodapé e o
//! bloqueio fora da camada de Chão.

use dioxus::html::Modifiers;

use super::drawing::watched_frame;
use super::map_editing::press;
use crate::routes::library::fixtures::dom_events::{mouse, rerender};

fn button_tag<'a>(html: &'a str, label: &str) -> &'a str {
    html.split("<button")
        .find(|piece| piece.contains(&format!("aria-label=\"{label}\"")))
        .expect("the button is rendered")
}

#[test]
fn each_shortcut_picks_its_tool_and_shows_its_bar_and_hint() {
    let cases = [
        (
            "b",
            "Pincel",
            "Pincel (B)",
            "Arraste para pintar · [ ] ou Shift+roda mudam a largura · Esc desiste do traço",
        ),
        (
            "c",
            "Célula",
            "Célula (C)",
            "Arraste para pintar células · [ ] ou Shift+roda mudam o tamanho",
        ),
        (
            "e",
            "Borracha",
            "Borracha (E)",
            "Arraste para apagar · [ ] ou Shift+roda mudam a largura · Esc desiste",
        ),
    ];
    for (key, title, label, hint) in cases {
        let (mut dom, listeners, _) = watched_frame();
        let frame = listeners.of("keydown")[0];
        press(&mut dom, frame, key, Modifiers::empty());
        let html = dioxus_ssr::render(&dom);
        assert!(
            button_tag(&html, label).contains("aria-pressed=\"true\""),
            "{html}"
        );
        assert!(
            html.contains(&format!("class=\"style-bar__title\">{title}</span>")),
            "{html}"
        );
        assert!(html.contains(hint), "{html}");
    }
}

#[test]
fn a_walls_layer_disables_painting_and_shapes_and_says_why() {
    let (mut dom, listeners, _) = watched_frame();
    let frame = listeners.of("keydown")[0];
    press(&mut dom, frame, "b", Modifiers::empty());
    mouse(&dom, "click", listeners.with_attr("title", "Paredes"));
    rerender(&mut dom);
    let html = dioxus_ssr::render(&dom);
    for label in ["Pincel (B)", "Célula (C)", "Retângulo (R)"] {
        assert!(
            button_tag(&html, label).contains(" disabled"),
            "{label}: {html}"
        );
    }
    let eraser = button_tag(&html, "Borracha (E)");
    assert!(!eraser.contains(" disabled"), "{eraser}");
    assert!(
        html.contains("Pintura e formas só vão numa camada de chão. Escolha uma camada de chão ou crie uma com o +."),
        "{html}"
    );
    assert!(!html.contains("style-bar__title"), "{html}");
}

#[test]
fn the_item_eraser_changes_the_status_hint() {
    let (mut dom, listeners, _) = watched_frame();
    let frame = listeners.of("keydown")[0];
    let bar = press(&mut dom, frame, "e", Modifiers::empty());
    mouse(&dom, "click", bar.with_attr("data-option", "eraser-item"));
    rerender(&mut dom);
    let html = dioxus_ssr::render(&dom);
    assert!(
        html.contains("Clique ou arraste para apagar o item de cima"),
        "{html}"
    );
}
