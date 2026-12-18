//! O painel Camadas ligado à tela: as linhas, a opacidade da ativa e cada
//! evento do painel virando comando no mapa em edição.

use std::sync::Arc;

use daidalos_core::commands::{CommandError, EditCommand};
use daidalos_core::document::{Layer, LayerName, MapDocument};
use dioxus::prelude::*;

use crate::editor::frame::{LayerRow, LayersPanelEvent, next_layer_name};
use crate::editor::map_editing::{LayerKind, MapEditing};
use crate::i18n::use_translator;
use crate::services::IdSource;

/// As linhas do painel Camadas: de cima para baixo (o inverso do documento).
pub(super) fn layer_rows(document: &MapDocument) -> Vec<LayerRow> {
    document
        .layers()
        .iter()
        .rev()
        .map(|layer| LayerRow {
            id: layer.id(),
            name: layer.name().clone(),
            kind: LayerKind::of(layer),
            visible: layer.visible(),
            locked: layer.locked(),
        })
        .collect()
}

/// A opacidade da camada ativa em 0–100; sem ativa, `None`.
pub(super) fn active_opacity_percent(state: &MapEditing) -> Option<u8> {
    let layer = state.document().layer(state.active_layer()?)?;
    let percent = (layer.opacity().get() * 100.0).round();
    (0..=100_u8).find(|candidate| (f32::from(*candidate) - percent).abs() < 0.5)
}

/// O comando de cada evento do painel que é um comando só.
fn layer_command(event: LayersPanelEvent) -> Option<EditCommand> {
    Some(match event {
        LayersPanelEvent::Activate(_) | LayersPanelEvent::Create(_) => return None,
        LayersPanelEvent::Delete(id) => EditCommand::RemoveLayer { id },
        LayersPanelEvent::Rename(id, name) => EditCommand::RenameLayer { id, name },
        LayersPanelEvent::Move { id, to_index } => EditCommand::MoveLayer { id, to_index },
        LayersPanelEvent::SetVisible(id, visible) => EditCommand::SetLayerVisible { id, visible },
        LayersPanelEvent::SetLocked(id, locked) => EditCommand::SetLayerLocked { id, locked },
        LayersPanelEvent::SetOpacity(id, opacity) => EditCommand::SetLayerOpacity { id, opacity },
    })
}

/// Cria "<base> <n>" do tipo pedido acima da ativa (no topo, sem ativa) e a
/// torna ativa.
fn create_layer(
    state: &mut MapEditing,
    ids: &dyn IdSource,
    base: &str,
    kind: LayerKind,
) -> Result<(), CommandError> {
    let layers = state.document().layers();
    let taken: Vec<&str> = layers.iter().map(|layer| layer.name().as_str()).collect();
    let text = next_layer_name(base, &taken);
    let Ok(name) = LayerName::new(&text) else {
        tracing::warn!(name = %text, "new layer name out of 1..=80 chars");
        return Ok(());
    };
    let index = state
        .active_layer()
        .and_then(|active| layers.iter().position(|layer| layer.id() == active))
        .map_or(layers.len(), |below| below + 1);
    let id = ids.layer_id();
    let layer = match kind {
        LayerKind::Floor => Layer::floor(id, name),
        LayerKind::Walls => Layer::walls_layer(id, name),
        LayerKind::Objects => Layer::objects_layer(id, name),
        LayerKind::Lighting => Layer::lighting_layer(id, name),
        LayerKind::Notes => Layer::notes_layer(id, name),
    };
    state.execute(EditCommand::AddLayer { layer, index })?;
    state.set_active_layer(id);
    Ok(())
}

/// Aplica o evento do painel Camadas ao mapa em edição; a recusa do core fica
/// no log (o documento não muda).
fn apply_layer_event(
    mut editing: Signal<Option<MapEditing>>,
    ids: Option<&dyn IdSource>,
    base: &str,
    event: LayersPanelEvent,
) {
    let mut guard = editing.write();
    let Some(state) = guard.as_mut() else { return };
    let outcome = match (event, ids) {
        (LayersPanelEvent::Activate(id), _) => {
            state.set_active_layer(id);
            Ok(())
        }
        (LayersPanelEvent::Create(kind), Some(ids)) => create_layer(state, ids, base, kind),
        (event, _) => layer_command(event).map_or(Ok(()), |command| state.execute(command)),
    };
    if let Err(error) = outcome {
        tracing::warn!(%error, "layer change refused");
    }
}

/// A chave Fluent do nome-base da camada que o evento cria.
const fn new_layer_base_key(event: &LayersPanelEvent) -> &'static str {
    match event {
        LayersPanelEvent::Create(LayerKind::Walls) => "editor-layers-new-base-walls",
        LayersPanelEvent::Create(LayerKind::Objects) => "editor-layers-new-base-objects",
        LayersPanelEvent::Create(LayerKind::Lighting) => "editor-layers-new-base-lighting",
        LayersPanelEvent::Create(LayerKind::Notes) => "editor-layers-new-base-notes",
        _ => "editor-layers-new-base",
    }
}

/// O tratador do painel Camadas; sem mapa em edição, nenhum. Sem a
/// `IdSource` no contexto, criar não faz nada (e fica no log).
pub(super) fn use_layer_events(
    editing: Signal<Option<MapEditing>>,
) -> Option<EventHandler<LayersPanelEvent>> {
    let translator = use_translator();
    let ids = try_use_context::<Arc<dyn IdSource>>();
    let on_event = use_callback(move |event: LayersPanelEvent| {
        if ids.is_none() && matches!(event, LayersPanelEvent::Create(_)) {
            tracing::warn!("no IdSource in the context: the layer was not created");
        }
        let base = translator.tr(new_layer_base_key(&event));
        apply_layer_event(editing, ids.as_deref(), &base, event);
    });
    editing.read().is_some().then_some(on_event)
}
