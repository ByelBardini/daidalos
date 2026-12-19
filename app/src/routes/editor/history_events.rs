//! Desfazer e refazer do mapa em edição: as teclas e os botões da barra de
//! título.

use dioxus::prelude::*;

use crate::editor::frame::TitleBarHistory;
use crate::editor::history_keys::HistoryAction;
use crate::editor::map_editing::MapEditing;

/// Desfaz ou refaz um passo; a recusa do core fica no log (o documento não
/// muda).
pub(super) fn step_history(mut editing: Signal<Option<MapEditing>>, action: HistoryAction) {
    let mut guard = editing.write();
    let Some(state) = guard.as_mut() else { return };
    let stepped = match action {
        HistoryAction::Undo => state.undo(),
        HistoryAction::Redo => state.redo(),
    };
    if let Err(error) = stepped {
        tracing::warn!(%error, ?action, "history step refused");
    }
}

/// Desfazer e refazer da barra de título; sem mapa em edição, nenhum.
pub(super) fn use_title_bar_history(
    editing: Signal<Option<MapEditing>>,
) -> Option<TitleBarHistory> {
    let on_undo = use_callback(move |()| step_history(editing, HistoryAction::Undo));
    let on_redo = use_callback(move |()| step_history(editing, HistoryAction::Redo));
    let guard = editing.read();
    let state = guard.as_ref()?;
    Some(TitleBarHistory {
        can_undo: state.can_undo(),
        can_redo: state.can_redo(),
        on_undo,
        on_redo,
    })
}
