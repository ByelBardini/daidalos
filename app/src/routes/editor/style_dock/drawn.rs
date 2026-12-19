//! O que as barras e as teclas mudam nas formas e paredes selecionadas: o
//! estilo, o espelho e a ordem. Cada mudança é um passo de undo.

use daidalos_core::commands::EditCommand;
use dioxus::prelude::*;

use crate::editor::frame::{StyleEdit, WallStyleEdit};
use crate::editor::map_editing::MapEditing;
use crate::editor::selection_gesture::LayerSelection;
use crate::editor::shape_actions::{ArrangeAction, shape_command};
use crate::editor::wall_actions::wall_command;
use crate::editor::wall_selection::SelectedWalls;

use super::selected_shapes;

/// O que as barras mudam nas formas e paredes selecionadas. Um tratador só: o
/// conjunto das barras passa por valor e tem limite de tamanho.
#[derive(Debug, Clone)]
pub(super) enum DrawnEdit {
    Shapes(StyleEdit),
    Walls(WallStyleEdit),
    Arrange(ArrangeAction),
}

/// O tratador; devolve se havia o que mudar.
pub(super) fn use_drawn_style(editing: Signal<Option<MapEditing>>) -> Callback<DrawnEdit, bool> {
    use_callback(move |edit: DrawnEdit| match edit {
        DrawnEdit::Shapes(edit) => restyle_shapes(editing, edit),
        DrawnEdit::Walls(edit) => restyle_walls(editing, &edit),
        DrawnEdit::Arrange(action) => apply_arrange(editing, action),
    })
}

fn restyle_shapes(mut editing: Signal<Option<MapEditing>>, edit: StyleEdit) -> bool {
    let mut guard = editing.write();
    let Some(state) = guard.as_mut() else {
        return false;
    };
    let (Some(layer), Some(shown)) = (state.active_layer(), selected_shapes(state)) else {
        return false;
    };
    if let Err(error) = state.execute(edit.command(shown.style, layer, shown.ids)) {
        tracing::warn!(%error, "selection style refused");
    }
    true
}

fn restyle_walls(mut editing: Signal<Option<MapEditing>>, edit: &WallStyleEdit) -> bool {
    let mut guard = editing.write();
    let Some(state) = guard.as_mut() else {
        return false;
    };
    let shown = SelectedWalls::of(state.active_walls(), state.wall_selection());
    let command = state
        .active_layer()
        .and_then(|layer| shown?.restyle(layer, edit));
    let Some(command) = command else {
        return false;
    };
    if let Err(error) = state.execute(command) {
        tracing::warn!(%error, "wall selection style refused");
    }
    true
}

/// Espelha ou reordena as formas ou paredes selecionadas num passo de undo;
/// devolve se havia alguma (já na ponta, a tecla é usada sem passo novo).
fn apply_arrange(mut editing: Signal<Option<MapEditing>>, action: ArrangeAction) -> bool {
    let mut guard = editing.write();
    let Some(state) = guard.as_mut() else {
        return false;
    };
    let shapes = selected_shapes(state).is_some();
    let walls = SelectedWalls::of(state.active_walls(), state.wall_selection()).is_some();
    if !shapes && !walls {
        return false;
    }
    let command = arrange_command(state, action);
    if let Some(Err(error)) = command.map(|command| state.execute(command)) {
        tracing::warn!(%error, ?action, "arrange refused");
    }
    true
}

/// Só uma das duas seleções existe: a camada ativa é de um tipo.
fn arrange_command(state: &MapEditing, action: ArrangeAction) -> Option<EditCommand> {
    let layer_id = state.active_layer()?;
    let shapes = state.document().layer(layer_id)?.shapes();
    let selection = LayerSelection {
        shapes,
        selected: state.selection(),
    };
    shape_command(action, layer_id, selection).or_else(|| {
        let chosen = &state.wall_selection().walls;
        wall_command(action, layer_id, state.active_walls(), chosen)
    })
}
