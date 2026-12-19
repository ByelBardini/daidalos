//! O pincel de dispersão ligado à tela: o círculo sob o cursor, o arraste com
//! a prévia e, ao soltar, um `AddObjects` só (um passo de undo). A semente de
//! cada arraste sai de um id novo da `IdSource`.

use std::sync::Arc;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{ObjectId, PlacedObject};
use daidalos_core::geometry::WorldPoint;
use dioxus::prelude::*;
use uuid::Uuid;

use super::DrawPointer;
use crate::editor::frame::{ObjectChoice, ScatterBar};
use crate::editor::map_editing::MapEditing;
use crate::editor::paint_settings::SizeStep;
use crate::editor::scatter_painting::ScatterPainting;
use crate::editor::viewport::{DraftShape, DraftView};
use crate::services::{IdSource, ScatterSet, ScatterSetError, ScatterSetName};

/// O pincel, o ponto sob o cursor e de onde vêm a semente e os ids.
#[derive(Clone, Copy, PartialEq)]
pub(in super::super) struct ScatterToolState {
    painting: Signal<ScatterPainting>,
    cursor: Signal<Option<WorldPoint>>,
    start: Callback<WorldPoint>,
    finish: Callback<()>,
    editing: Signal<Option<MapEditing>>,
}

/// A semente de um arraste: as duas metades do id, para o relógio do UUID v7
/// não deixar arrastes seguidos parecidos.
fn seed_of(id: ObjectId) -> u64 {
    let (high, low) = id.as_uuid().as_u64_pair();
    high ^ low
}

/// Os objetos do arraste na camada ativa, num comando só.
fn add_scattered(mut editing: Signal<Option<MapEditing>>, objects: Vec<PlacedObject>) {
    if objects.is_empty() {
        return;
    }
    let mut guard = editing.write();
    let Some(state) = guard.as_mut() else { return };
    let Some(layer) = state.active_layer() else {
        return;
    };
    if let Err(error) = state.execute(EditCommand::AddObjects { layer, objects }) {
        tracing::warn!(%error, "scattered objects refused");
    }
}

impl ScatterToolState {
    /// Sem a `IdSource` no contexto, o arraste não começa.
    pub(in super::super) fn use_new(editing: Signal<Option<MapEditing>>) -> Self {
        let mut painting = use_signal(ScatterPainting::default);
        let ids = use_hook(try_consume_context::<Arc<dyn IdSource>>);
        let seeds = ids.clone();
        let start = use_callback(move |at| {
            let Some(ids) = seeds.as_ref() else {
                tracing::warn!("no id source; nothing scattered");
                return;
            };
            painting.write().begin(at, seed_of(ids.object_id()));
        });
        let finish = use_callback(move |()| {
            let Some(ids) = ids.as_ref() else { return };
            if !painting.peek().is_painting() {
                return;
            }
            let Some(document) = editing
                .peek()
                .as_ref()
                .map(|state| state.document().clone())
            else {
                return;
            };
            let objects = painting.write().finish(&document, || ids.object_id());
            add_scattered(editing, objects);
        });
        Self {
            painting,
            cursor: use_signal(|| None),
            start,
            finish,
            editing,
        }
    }

    pub(super) fn press(self, mouse: DrawPointer) {
        if let Some(at) = mouse.raw_world() {
            self.start.call(at);
        }
    }

    pub(super) fn track(mut self, mouse: DrawPointer) {
        let at = mouse.raw_world();
        self.cursor.set(at);
        if let Some(at) = at.filter(|_| self.painting.peek().is_painting()) {
            self.painting.write().extend(at);
        }
    }

    pub(super) fn release(self) {
        self.finish.call(());
    }

    /// Desiste do arraste; `false` sem arraste.
    pub(in super::super) fn cancel(mut self) -> bool {
        self.painting.peek().is_painting() && self.painting.write().cancel()
    }

    pub(super) fn leave(mut self) {
        self.cancel();
        if self.cursor.peek().is_some() {
            self.cursor.set(None);
        }
    }

    /// Marca ou desmarca o objeto clicado no painel.
    pub(in super::super) fn toggle(mut self, choice: ObjectChoice) {
        self.painting.write().toggle(choice);
    }

    /// Marca os objetos do conjunto e ajusta a barra.
    pub(in super::super) fn apply(mut self, set: &ScatterSet) {
        self.painting.write().apply(set);
    }

    pub(in super::super) fn is_changed_from(self, set: &ScatterSet) -> bool {
        self.painting.read().is_changed_from(set)
    }

    /// O pincel como um conjunto de nome `name`, para gravar.
    pub(in super::super) fn as_set(
        self,
        name: ScatterSetName,
    ) -> Result<ScatterSet, ScatterSetError> {
        self.painting.peek().as_set(name)
    }

    pub(in super::super) fn nothing_chosen(self) -> bool {
        self.painting.read().chosen().is_empty()
    }

    /// Os marcados, para o painel.
    pub(in super::super) fn chosen(self) -> Vec<daidalos_core::document::ObjectRef> {
        let painting = self.painting.read();
        painting
            .chosen()
            .iter()
            .map(|choice| choice.asset.clone())
            .collect()
    }

    /// Um passo de Shift+roda no raio do pincel.
    pub(super) fn step(mut self, step: SizeStep) {
        let brush = self.painting.peek().brush();
        self.painting.write().set_brush(brush.stepped_radius(step));
    }

    /// A barra "Dispersão".
    pub(in super::super) fn bar(mut self) -> Element {
        let brush = self.painting.read().brush();
        rsx! {
            ScatterBar { brush, on_change: move |next| self.painting.write().set_brush(next) }
        }
    }

    /// O círculo do pincel e os objetos do arraste em curso.
    pub(super) fn view(self) -> Option<DraftView> {
        let painting = self.painting.read();
        // A prévia não entra no documento: os ids não são sorteados.
        let guard = self.editing.read();
        let objects = guard.as_ref().map_or_else(Vec::new, |state| {
            painting.objects(state.document(), || ObjectId::from_uuid(Uuid::nil()))
        });
        let center = *self.cursor.read();
        let radius = painting.brush().radius();
        let shown = center.is_some() || !objects.is_empty();
        shown.then_some(DraftView {
            shape: Some(DraftShape::Scatter {
                center,
                radius,
                objects,
            }),
            snap_cross: None,
        })
    }
}
