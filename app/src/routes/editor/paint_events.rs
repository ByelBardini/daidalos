//! A pintura ligada à moldura: as teclas (`[`, `]`, Esc e o Ctrl+Z no meio do
//! traço), a barra da ferramenta e a dica do rodapé que o modo troca.

use dioxus::prelude::*;

use super::viewport_pane::PaintGestureState;
use crate::editor::frame::{PaintBar, mode_hint_key};
use crate::editor::history_keys::history_action;
use crate::editor::paint_settings::{PaintTool, SizeStep};
use crate::editor::tool::EditorTool;

/// `[` ou `]` sozinhos; com Ctrl, Alt ou Meta não é passo.
fn size_step(key: &Key, modifiers: Modifiers) -> Option<SizeStep> {
    let command = Modifiers::CONTROL | Modifiers::ALT | Modifiers::META;
    if modifiers.intersects(command) {
        return None;
    }
    let Key::Character(text) = key else {
        return None;
    };
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(single), None) => SizeStep::from_key(single),
        _ => None,
    }
}

/// A tecla é da pintura: Esc, desfazer ou refazer com um traço em curso
/// desistem dele (o histórico não anda: a borracha guarda os itens do começo);
/// `[` e `]` mudam o tamanho de `paints`. Devolve se a tecla foi usada.
pub(super) fn paint_key(
    painting: PaintGestureState,
    paints: Option<PaintTool>,
    key: &Key,
    modifiers: Modifiers,
) -> bool {
    let gives_up = *key == Key::Escape || history_action(key, modifiers).is_some();
    if gives_up && painting.cancel() {
        return true;
    }
    let Some((tool, step)) = paints.zip(size_step(key, modifiers)) else {
        return false;
    };
    painting.step(tool, step);
    true
}

/// A barra do Pincel, da Célula ou da Borracha, com os valores de `painting`.
pub(super) fn paint_bar(painting: PaintGestureState, tool: PaintTool) -> Element {
    rsx! {
        PaintBar {
            tool,
            settings: painting.settings(),
            layer: painting.layer_kind(),
            on_change: move |next| painting.set_settings(next),
        }
    }
}

/// A dica do rodapé da borracha, que muda com a camada e o modo.
pub(super) fn paint_hint_key(
    painting: PaintGestureState,
    active: EditorTool,
) -> Option<&'static str> {
    mode_hint_key(active, painting.layer_kind(), &painting.settings())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn character(text: &str) -> Key {
        Key::Character(text.to_owned())
    }

    #[test]
    fn only_a_lone_bracket_is_a_size_step() {
        let none = Modifiers::empty();
        assert_eq!(size_step(&character("["), none), Some(SizeStep::Down));
        assert_eq!(size_step(&character("]"), none), Some(SizeStep::Up));
        assert_eq!(size_step(&character("]]"), none), None);
        assert_eq!(size_step(&Key::Escape, none), None);
        for held in [Modifiers::CONTROL, Modifiers::ALT, Modifiers::META] {
            assert_eq!(size_step(&character("]"), held), None, "{held:?}");
        }
    }
}
