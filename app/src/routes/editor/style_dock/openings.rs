//! A barra da porta e janela ligada à tela: a da próxima abertura, a da
//! selecionada (um passo de undo por mudança) e o X e o Y das duas.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::Opening;
use dioxus::prelude::*;

use crate::editor::frame::OpeningStyleBar;
use crate::editor::map_editing::MapEditing;
use crate::editor::opening_editing::{handled_opening, with_edit};
use crate::editor::opening_placing::{OpeningChoice, OpeningEdit};
use crate::i18n::Translator;

use super::counted;

/// Muda a abertura selecionada; `false` sem uma ou sem nada a mudar.
pub(super) fn use_opening_style(
    mut editing: Signal<Option<MapEditing>>,
) -> Callback<OpeningEdit, bool> {
    use_callback(move |edit: OpeningEdit| {
        let mut guard = editing.write();
        guard.as_mut().is_some_and(|state| restyle(state, edit))
    })
}

fn restyle(state: &mut MapEditing, edit: OpeningEdit) -> bool {
    let chosen = handled_opening(state.active_walls(), state.wall_selection());
    let wall = chosen.and_then(|(_, opening)| with_edit(state.active_walls(), opening.id, edit));
    let (Some(layer), Some(wall)) = (state.active_layer(), wall) else {
        return false;
    };
    let walls = vec![wall];
    state
        .execute(EditCommand::ReplaceWalls { layer, walls })
        .inspect_err(|error| tracing::warn!(%error, "opening style refused"))
        .is_ok()
}

/// X e Y da ferramenta Porta/Janela: com `next`, viram a próxima abertura;
/// devolve se a tecla foi usada.
pub(in crate::routes::editor) fn next_opening_key(
    next: Option<Signal<OpeningChoice>>,
    key: &Key,
    modifiers: Modifiers,
) -> bool {
    let (Some(mut next), Some(edit)) = (next, OpeningEdit::from_key(key, modifiers)) else {
        return false;
    };
    let edited = next().edited(edit);
    next.set(edited);
    true
}

pub(super) fn opening_selection_bar(
    translator: &Translator,
    opening: &Opening,
    on_change: Callback<OpeningEdit, bool>,
) -> Element {
    let title = counted(translator, "editor-opening-selection-count", 1);
    let choice = OpeningChoice::of(opening);
    rsx! {
        OpeningStyleBar {
            title,
            choice,
            on_change: move |edit| {
                on_change.call(edit);
            },
        }
    }
}

pub(super) fn next_opening_bar(
    translator: &Translator,
    mut next: Signal<OpeningChoice>,
) -> Element {
    let title = translator.tr("editor-opening-next");
    rsx! {
        OpeningStyleBar {
            title,
            choice: next(),
            on_change: move |edit| {
                let edited = next().edited(edit);
                next.set(edited);
            },
        }
    }
}
