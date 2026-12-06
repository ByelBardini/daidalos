//! A barra de estilo sobre o viewport ligada à tela: a da seleção, que
//! repinta as selecionadas por comando, ou a da próxima forma.

use dioxus::prelude::*;

use crate::editor::frame::{SelectedShapes, ShapeStyle, StyleBar, StyleEdit};
use crate::editor::map_editing::MapEditing;
use crate::i18n::{MessageArg, Translator};

/// As formas selecionadas da camada ativa e o estilo delas; sem seleção,
/// None.
pub(super) fn selected_shapes(state: &MapEditing) -> Option<SelectedShapes> {
    let layer = state.document().layer(state.active_layer()?)?;
    SelectedShapes::of(layer.shapes(), state.selection())
}

/// A barra de estilo: a da seleção ("2 formas selecionadas"), se houver;
/// senão, com `next_shape` (há uma forma escolhida numa camada que aceita
/// desenho), a da próxima forma (sem título), guardada nele.
pub(super) fn style_bar(
    translator: &Translator,
    selected: Option<SelectedShapes>,
    on_selection_style: EventHandler<StyleEdit>,
    next_shape: Option<Signal<ShapeStyle>>,
) -> Option<Element> {
    if let Some(selection) = selected {
        let count = u32::try_from(selection.ids.len()).unwrap_or(u32::MAX);
        let title = translator.tr_with(
            "editor-selection-count",
            &[("count", MessageArg::from(count))],
        );
        let (style, mixed) = (selection.style, selection.mixed);
        return Some(rsx! { StyleBar { title, style, mixed, on_change: on_selection_style } });
    }
    let mut next_shape = next_shape?;
    Some({
        rsx! {
            StyleBar {
                style: next_shape(),
                on_change: move |edit| {
                    let next = next_shape().edited(edit);
                    next_shape.set(next);
                },
            }
        }
    })
}

/// A barra de estilo da seleção: cada mudança vira um `SetShapeStyle` nas
/// selecionadas (um passo de undo); a recusa do core fica no log.
pub(super) fn use_selection_style(
    mut editing: Signal<Option<MapEditing>>,
) -> EventHandler<StyleEdit> {
    use_callback(move |edit: StyleEdit| {
        let mut guard = editing.write();
        let Some(state) = guard.as_mut() else { return };
        let (Some(layer), Some(shown)) = (state.active_layer(), selected_shapes(state)) else {
            return;
        };
        if let Err(error) = state.execute(edit.command(shown.style, layer, shown.ids)) {
            tracing::warn!(%error, "selection style refused");
        }
    })
}
