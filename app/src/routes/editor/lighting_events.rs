//! A seção "Iluminação do mapa" ligada à tela: cada mudança vira um
//! `SetLighting` no mapa em edição (um passo de undo).

use daidalos_core::commands::EditCommand;
use daidalos_core::document::LightingSettings;
use dioxus::prelude::*;

use crate::editor::map_editing::MapEditing;

/// O tratador da seção; sem mapa em edição, nenhum. A recusa do core fica no
/// log (o documento não muda).
pub(super) fn use_lighting_events(
    mut editing: Signal<Option<MapEditing>>,
) -> Option<EventHandler<LightingSettings>> {
    let on_change = use_callback(move |settings: LightingSettings| {
        let mut guard = editing.write();
        let Some(state) = guard.as_mut() else { return };
        if let Err(error) = state.execute(EditCommand::SetLighting { settings }) {
            tracing::warn!(%error, "lighting change refused");
        }
    });
    editing.read().is_some().then_some(on_change)
}
