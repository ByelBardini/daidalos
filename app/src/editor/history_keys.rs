//! As teclas do histórico: Ctrl+Z desfaz; Ctrl+Y e Ctrl+Shift+Z refazem.

use dioxus::prelude::{Key, Modifiers};

/// Um pedido ao histórico, do teclado ou dos botões da barra de título.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::history_keys::HistoryAction;
///
/// assert_ne!(HistoryAction::Undo, HistoryAction::Redo);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryAction {
    /// Desfaz o último passo.
    Undo,
    /// Refaz o último passo desfeito.
    Redo,
}

/// A ação de histórico de uma tecla, ou `None`: só com Ctrl (sem Alt nem
/// Meta); a letra vale maiúscula ou minúscula, porque com Shift o `Key` chega
/// como "Z".
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::history_keys::{HistoryAction, history_action};
/// use dioxus::prelude::{Key, Modifiers};
///
/// let undo = history_action(&Key::Character("z".to_owned()), Modifiers::CONTROL);
/// assert_eq!(undo, Some(HistoryAction::Undo));
/// ```
#[must_use]
pub fn history_action(key: &Key, modifiers: Modifiers) -> Option<HistoryAction> {
    if !modifiers.contains(Modifiers::CONTROL)
        || modifiers.intersects(Modifiers::ALT | Modifiers::META)
    {
        return None;
    }
    let Key::Character(text) = key else {
        return None;
    };
    let shifted = modifiers.contains(Modifiers::SHIFT);
    match text.to_lowercase().as_str() {
        "z" if shifted => Some(HistoryAction::Redo),
        "z" => Some(HistoryAction::Undo),
        "y" => Some(HistoryAction::Redo),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn character(text: &str) -> Key {
        Key::Character(text.to_owned())
    }

    #[test]
    fn control_z_undoes() {
        let action = history_action(&character("z"), Modifiers::CONTROL);
        assert_eq!(action, Some(HistoryAction::Undo));
    }

    #[test]
    fn control_shift_z_redoes_with_the_uppercase_key() {
        let action = history_action(&character("Z"), Modifiers::CONTROL | Modifiers::SHIFT);
        assert_eq!(action, Some(HistoryAction::Redo));
    }

    #[test]
    fn control_y_redoes() {
        let action = history_action(&character("y"), Modifiers::CONTROL);
        assert_eq!(action, Some(HistoryAction::Redo));
    }

    #[test]
    fn z_without_control_is_not_history() {
        assert_eq!(history_action(&character("z"), Modifiers::empty()), None);
        assert_eq!(history_action(&character("Z"), Modifiers::SHIFT), None);
    }

    #[test]
    fn control_with_alt_or_meta_is_not_history() {
        for extra in [Modifiers::ALT, Modifiers::META] {
            let action = history_action(&character("z"), Modifiers::CONTROL | extra);
            assert_eq!(action, None, "{extra:?}");
        }
    }

    #[test]
    fn other_control_letters_are_not_history() {
        assert_eq!(history_action(&character("s"), Modifiers::CONTROL), None);
        assert_eq!(history_action(&Key::Enter, Modifiers::CONTROL), None);
    }
}
