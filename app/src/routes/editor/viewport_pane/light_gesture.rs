//! A ferramenta Luz ligada à tela: o ponteiro vira a prévia sob o cursor e o
//! clique vira um `AddLights` na camada ativa (um passo de undo), com o estilo
//! da barra "Próxima luz".

use std::sync::Arc;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::LightId;
use dioxus::prelude::*;
use uuid::Uuid;

use super::{DrawPointer, SnappedCursor};
use crate::editor::frame::LightBar;
use crate::editor::light_placing::LightPlacing;
use crate::editor::light_selection::LightEdit;
use crate::editor::map_editing::MapEditing;
use crate::editor::paint_settings::SizeStep;
use crate::editor::viewport::{DraftShape, DraftView};
use crate::i18n::Translator;
use crate::services::IdSource;

/// A próxima luz, o ponto sob o cursor e o destino do clique.
#[derive(Clone, Copy, PartialEq)]
pub(in super::super) struct LightToolState {
    placing: Signal<LightPlacing>,
    pointer: Signal<Option<SnappedCursor>>,
    place: Callback<SnappedCursor>,
    editing: Signal<Option<MapEditing>>,
}

/// Põe a próxima luz no cursor, na camada ativa; a recusa do core fica no log.
fn add_light(
    mut editing: Signal<Option<MapEditing>>,
    placing: LightPlacing,
    id: LightId,
    cursor: SnappedCursor,
) {
    let mut guard = editing.write();
    let Some(state) = guard.as_mut() else { return };
    let Some(layer) = state.active_layer() else {
        return;
    };
    let lights = vec![placing.placed_on(id, cursor.spot(), state.document())];
    if let Err(error) = state.execute(EditCommand::AddLights { layer, lights }) {
        tracing::warn!(%error, "light refused");
    }
}

impl LightToolState {
    /// O id vem da [`IdSource`] do contexto; sem ela, o clique não coloca.
    pub(in super::super) fn use_new(editing: Signal<Option<MapEditing>>) -> Self {
        let placing = use_signal(LightPlacing::default);
        let ids = use_hook(try_consume_context::<Arc<dyn IdSource>>);
        let place = use_callback(move |cursor| {
            let Some(ids) = ids.as_ref() else {
                tracing::warn!("no id source; light not placed");
                return;
            };
            add_light(editing, *placing.peek(), ids.light_id(), cursor);
        });
        Self {
            placing,
            pointer: use_signal(|| None),
            place,
            editing,
        }
    }

    pub(super) fn track(mut self, mouse: DrawPointer) {
        self.pointer.set(SnappedCursor::of(mouse));
    }

    pub(super) fn leave(mut self) {
        if self.pointer.peek().is_some() {
            self.pointer.set(None);
        }
    }

    pub(super) fn press(self, mouse: DrawPointer) {
        if let Some(cursor) = SnappedCursor::of(mouse) {
            self.place.call(cursor);
        }
    }

    /// Um passo de Shift+roda no raio da próxima luz.
    pub(super) fn step(mut self, step: SizeStep) {
        self.placing.write().step_radius(step);
    }

    /// A barra "Próxima luz".
    pub(in super::super) fn bar(mut self, translator: &Translator) -> Element {
        let source = self.placing.read().source();
        rsx! {
            LightBar {
                title: translator.tr("light-bar-next"),
                source,
                on_change: move |edit: LightEdit| {
                    let next = edit.apply(self.placing.peek().source());
                    self.placing.write().set_source(next);
                },
            }
        }
    }

    /// O alcance da próxima luz onde o clique a poria, com a cruz do snap.
    pub(super) fn view(self) -> Option<DraftView> {
        let cursor = (*self.pointer.read())?;
        let guard = self.editing.read();
        let document = guard.as_ref()?.document();
        // A prévia não entra no documento: o id não é sorteado.
        let preview = LightId::from_uuid(Uuid::nil());
        let light = self
            .placing
            .read()
            .placed_on(preview, cursor.spot(), document);
        Some(DraftView {
            shape: Some(DraftShape::Light(light)),
            snap_cross: cursor.snap_cross(),
        })
    }
}
