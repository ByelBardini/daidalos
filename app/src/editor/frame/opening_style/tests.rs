use super::*;
use crate::i18n::Translator;

#[component]
fn Bar(choice: OpeningChoice) -> Element {
    rsx! { OpeningStyleBar { title: "Próxima abertura", choice, on_change: |_| {} } }
}

fn render(edits: &[OpeningEdit]) -> String {
    let start = OpeningChoice::default();
    let choice = edits
        .iter()
        .fold(start, |choice, &edit| choice.edited(edit));
    let mut dom = VirtualDom::new_with_props(Bar, BarProps { choice });
    dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

fn assert_all(html: &str, parts: &[&str]) {
    for part in parts {
        assert!(html.contains(part), "{part}: {html}");
    }
}

#[test]
fn a_door_offers_four_sprites_the_open_switch_and_both_flips() {
    let html = render(&[
        OpeningEdit::Sprite(OpeningSprite::DoorReinforced),
        OpeningEdit::Flip(Mirror::Vertical),
    ]);
    assert_eq!(
        html.matches("class=\"opening-sprite\"").count(),
        4,
        "{html}"
    );
    assert_all(
        &html,
        &[
            "Próxima abertura",
            "aria-checked=\"true\" aria-label=\"Porta\"",
            "aria-checked=\"true\" aria-label=\"Porta reforçada\"",
            "aria-checked=\"false\" aria-label=\"Porta de madeira\"",
            "aria-label=\"Porta dupla\"",
            "aria-label=\"Grade de ferro\"",
            "aria-checked=\"false\" aria-label=\"Aberta\"",
            "aria-label=\"Trocar o lado da dobradiça (X)\" aria-pressed=\"false\"",
            "aria-label=\"Trocar o lado de abrir (Y)\" aria-pressed=\"true\"",
            "src=\"data:image/png;base64,",
        ],
    );
}

#[test]
fn a_window_offers_three_sprites_and_no_open_switch() {
    let html = render(&[OpeningEdit::Kind(OpeningKind::Window)]);
    assert_eq!(
        html.matches("class=\"opening-sprite\"").count(),
        3,
        "{html}"
    );
    assert!(!html.contains("Aberta"), "{html}");
    assert_all(
        &html,
        &[
            "aria-checked=\"true\" aria-label=\"Janela\"",
            "aria-checked=\"false\" aria-label=\"Porta\"",
            "aria-checked=\"true\" aria-label=\"Janela de vidro\"",
            "aria-label=\"Janela com grades\"",
            "aria-label=\"Janela com venezianas\"",
        ],
    );
}
