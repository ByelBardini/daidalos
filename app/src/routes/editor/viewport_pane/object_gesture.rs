//! A ferramenta Objeto ligada à tela: o ponteiro vira a prévia sob o cursor,
//! o clique vira `AddObjects` na camada ativa (um passo de undo) e o painel, a
//! roda, as teclas e a barra mudam o próximo objeto. E a Selecionar na camada
//! de Objetos: o gesto, a prévia e as ações sobre os selecionados.

use std::rc::Rc;
use std::sync::Arc;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{Layer, LayerId, MapDocument, ObjectId, PlacedObject};
use dioxus::html::geometry::WheelDelta;
use dioxus::prelude::*;
use uuid::Uuid;

use super::{DrawPointer, SnappedCursor};
use crate::editor::frame::{ObjectBar, ObjectChoice, ObjectTintControls, ObjectsPanelState};
use crate::editor::map_editing::MapEditing;
use crate::editor::object_placing::{Mirror, ObjectPlacing};
use crate::editor::object_selection::{
    ObjectAction, ObjectGesture, ObjectHandle, ObjectLayerSelection, ObjectLightEdit,
    ObjectRelease, ObjectTint, TintEdit,
};
use crate::editor::viewport::{DraftShape, DraftView, SelectionView};
use crate::i18n::Translator;
use crate::services::IdSource;

/// O próximo objeto, o ponto sob o cursor e o destino do clique.
#[derive(Clone, Copy, PartialEq)]
pub(in super::super) struct ObjectToolState {
    placing: Signal<ObjectPlacing>,
    pointer: Signal<Option<SnappedCursor>>,
    place: Callback<SnappedCursor>,
    editing: Signal<Option<MapEditing>>,
}

/// Coloca o próximo objeto no cursor, na camada ativa; sem escolha, nada muda, e
/// a recusa do core fica no log.
fn add_object(
    mut editing: Signal<Option<MapEditing>>,
    placing: &ObjectPlacing,
    ids: &dyn IdSource,
    cursor: SnappedCursor,
) {
    let mut guard = editing.write();
    let Some(state) = guard.as_mut() else { return };
    let Some(object) = placing.placed_on(ids.object_id(), cursor.spot(), state.document()) else {
        return;
    };
    let Some(layer) = state.active_layer() else {
        return;
    };
    let objects = vec![object];
    if let Err(error) = state.execute(EditCommand::AddObjects { layer, objects }) {
        tracing::warn!(%error, "object refused");
    }
}

impl ObjectToolState {
    /// O id vem da [`IdSource`] do contexto; sem ela, o clique não coloca.
    pub(in super::super) fn use_new(editing: Signal<Option<MapEditing>>) -> Self {
        let placing = use_signal(ObjectPlacing::default);
        let ids = use_hook(try_consume_context::<Arc<dyn IdSource>>);
        let place = use_callback(move |cursor| {
            let Some(ids) = ids.clone() else {
                tracing::warn!("no id source; object not placed");
                return;
            };
            add_object(editing, &placing.peek(), &*ids, cursor);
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

    /// Shift gira e Alt escala; sem eles não faz nada.
    pub(super) fn wheel(mut self, delta: WheelDelta, modifiers: Modifiers) -> bool {
        let mut next = self.placing.peek().clone();
        let used = next.wheel(delta, modifiers);
        if used {
            self.placing.set(next);
        }
        used
    }

    /// `X` e `Y`; devolve se a tecla foi usada.
    pub(in super::super) fn key(mut self, key: &Key, modifiers: Modifiers) -> bool {
        let mut next = self.placing.peek().clone();
        let used = next.key(key, modifiers);
        if used {
            self.placing.set(next);
        }
        used
    }

    /// O objeto clicado no painel vira o próximo.
    pub(in super::super) fn pick(mut self, choice: ObjectChoice) {
        self.placing.write().pick(choice);
    }

    /// O que o painel Objetos marca e a referência de cada objeto do mapa.
    pub(in super::super) fn panel_state(self, document: &MapDocument) -> ObjectsPanelState {
        let placing = self.placing.read();
        let chosen = placing.choice().map(|choice| choice.asset.clone());
        ObjectsPanelState {
            chosen: chosen.into_iter().collect(),
            placed: document
                .layers()
                .iter()
                .flat_map(Layer::objects)
                .map(|object| object.asset.clone())
                .collect(),
            sets: None,
        }
    }

    /// A barra "Próximo objeto".
    pub(in super::super) fn bar(mut self, translator: &Translator) -> Element {
        let placing = self.placing.read();
        let flipped = (
            placing.mirrored(Mirror::Horizontal),
            placing.mirrored(Mirror::Vertical),
        );
        let tint = ObjectTint::single(placing.tint());
        rsx! {
            ObjectBar {
                title: translator.tr("object-bar-next"),
                rotation: placing.rotation(),
                scale: placing.scale(),
                flipped,
                on_mirror: move |axis| self.placing.write().mirror(axis),
                tint_row: rsx! {
                    ObjectTintControls { tint, on_change: move |edit| self.placing.write().retint(edit) }
                },
            }
        }
    }

    /// O fantasma do próximo objeto sob o cursor.
    fn ghost(self) -> Option<PlacedObject> {
        let cursor = (*self.pointer.read())?;
        // A prévia não entra no documento: o id não é sorteado.
        let preview = ObjectId::from_uuid(Uuid::nil());
        let guard = self.editing.read();
        let document = guard.as_ref()?.document();
        self.placing
            .read()
            .placed_on(preview, cursor.spot(), document)
    }

    /// A prévia para o viewport, com a cruz do snap.
    pub(super) fn view(self) -> Option<DraftView> {
        let ghost = self.ghost()?;
        let snap_cross = (*self.pointer.read()).and_then(SnappedCursor::snap_cross);
        Some(DraftView {
            shape: Some(DraftShape::Object(ghost)),
            snap_cross,
        })
    }
}

fn layer_selection(state: &MapEditing) -> ObjectLayerSelection<'_> {
    ObjectLayerSelection {
        objects: state.active_objects(),
        selected: state.object_selection(),
    }
}

/// Aplica `action` nos objetos selecionados (um passo de undo); `false` sem
/// objeto selecionado.
pub(in super::super) fn apply_object_action(
    mut editing: Signal<Option<MapEditing>>,
    ids: Option<&dyn IdSource>,
    action: ObjectAction,
) -> bool {
    let mut guard = editing.write();
    let Some(state) = guard.as_mut() else {
        return false;
    };
    let edit = state
        .active_layer()
        .and_then(|layer| action.edit(layer, layer_selection(state), ids));
    let Some(edit) = edit else { return false };
    if let Err(error) = state.execute(edit.command) {
        tracing::warn!(%error, ?action, "object selection change refused");
    } else if let Some(selected) = edit.select {
        state.select_objects(selected);
    }
    true
}

/// Liga, ajusta ou desliga a luz e o bloqueio dos selecionados num passo de
/// undo; a recusa do core fica no log.
pub(in super::super) fn apply_object_light(
    mut editing: Signal<Option<MapEditing>>,
    edit: ObjectLightEdit,
) {
    let mut guard = editing.write();
    let Some(state) = guard.as_mut() else { return };
    let command = state
        .active_layer()
        .and_then(|layer| edit.command(layer, layer_selection(state)));
    let Some(command) = command else { return };
    if let Err(error) = state.execute(command) {
        tracing::warn!(%error, ?edit, "object light change refused");
    }
}

/// Tinge os selecionados num passo de undo; a recusa do core fica no log.
pub(in super::super) fn apply_object_tint(mut editing: Signal<Option<MapEditing>>, edit: TintEdit) {
    let mut guard = editing.write();
    let Some(state) = guard.as_mut() else { return };
    let command = state
        .active_layer()
        .and_then(|layer| edit.command(layer, layer_selection(state)));
    let Some(command) = command else { return };
    if let Err(error) = state.execute(command) {
        tracing::warn!(%error, ?edit, "object tint refused");
    }
}

/// O documento com os objetos como a prévia do gesto os deixa.
fn previewed(
    document: Rc<MapDocument>,
    layer: Option<LayerId>,
    objects: Vec<PlacedObject>,
) -> Rc<MapDocument> {
    let Some(layer) = layer else { return document };
    let mut copy = (*document).clone();
    match (EditCommand::ReplaceObjects { layer, objects }).apply(&mut copy) {
        Ok(_) => Rc::new(copy),
        Err(error) => {
            tracing::warn!(%error, "object preview refused");
            document
        }
    }
}

/// O que o cursor pega parado em cima: uma alça ou um objeto selecionado.
fn hover_class(state: &MapEditing, mouse: DrawPointer) -> Option<&'static str> {
    let layer = layer_selection(state);
    match layer.handle_under(mouse.camera, mouse.at) {
        Some(ObjectHandle::Corner) => return Some("editor-viewport--resize-nwse"),
        Some(ObjectHandle::Rotate) => return Some("editor-viewport--rotate"),
        None => {}
    }
    let point = mouse.camera.screen_to_world(mouse.at).ok()?;
    let top = layer.top_at(point)?;
    layer
        .selected
        .contains(&top.id)
        .then_some("editor-viewport--move")
}

/// Se a camada ativa tem objeto para a Selecionar pegar.
fn holds_objects(editing: Signal<Option<MapEditing>>) -> bool {
    let guard = editing.peek();
    guard
        .as_ref()
        .is_some_and(|state| !state.active_objects().is_empty())
}

/// O gesto em curso e a classe do cursor parado.
#[derive(Clone, Copy, PartialEq, Default)]
struct ObjectHold {
    gesture: ObjectGesture,
    hover: Option<&'static str>,
}

/// O gesto da Selecionar numa camada de Objetos. Cada método devolve `false`
/// (ou `None`) quando a camada ativa não tem objetos.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct ObjectPointer {
    hold: Signal<ObjectHold>,
}

impl ObjectPointer {
    pub(super) fn use_new() -> Self {
        Self {
            hold: use_signal(ObjectHold::default),
        }
    }

    pub(super) fn cancel(mut self) {
        if *self.hold.peek() != ObjectHold::default() {
            self.hold.set(ObjectHold::default());
        }
    }

    pub(super) fn press(
        mut self,
        mut editing: Signal<Option<MapEditing>>,
        mouse: DrawPointer,
        shift: bool,
    ) -> bool {
        if !holds_objects(editing) {
            return false;
        }
        let Ok(point) = mouse.camera.screen_to_world(mouse.at) else {
            return true;
        };
        let pressed = editing.peek().as_ref().map(|state| {
            let layer = layer_selection(state);
            let handle = layer.handle_under(mouse.camera, mouse.at);
            ObjectGesture::press(layer, point, handle, shift)
        });
        let Some((gesture, selection)) = pressed else {
            return true;
        };
        self.hold.write().gesture = gesture;
        if let Some(selection) = selection
            && let Some(state) = editing.write().as_mut()
        {
            state.select_objects(selection);
        }
        true
    }

    /// `free` (Alt) solta o giro dos passos de 15°.
    pub(super) fn track(
        mut self,
        editing: Signal<Option<MapEditing>>,
        mouse: DrawPointer,
        free: bool,
    ) -> bool {
        if !holds_objects(editing) {
            return false;
        }
        if self.hold.peek().gesture == ObjectGesture::Idle {
            let class = editing
                .peek()
                .as_ref()
                .and_then(|state| hover_class(state, mouse));
            self.point_at(class);
        } else if let Ok(point) = mouse.camera.screen_to_world(mouse.at) {
            self.hold.write().gesture.drag(point, mouse.snap, free);
        }
        true
    }

    fn point_at(mut self, class: Option<&'static str>) {
        if self.hold.peek().hover != class {
            self.hold.write().hover = class;
        }
    }

    pub(super) fn release(mut self, mut editing: Signal<Option<MapEditing>>) -> bool {
        if !holds_objects(editing) {
            return false;
        }
        let gesture = std::mem::take(&mut self.hold.write().gesture);
        let outcome = editing.peek().as_ref().and_then(|state| {
            let layer = state.active_layer()?;
            gesture.release(layer, layer_selection(state))
        });
        let Some(outcome) = outcome else { return true };
        let mut guard = editing.write();
        let Some(state) = guard.as_mut() else {
            return true;
        };
        match outcome {
            ObjectRelease::Select(ids) => state.select_objects(ids),
            ObjectRelease::Command(command) => {
                if let Err(error) = state.execute(command) {
                    tracing::warn!(%error, "object gesture refused");
                }
            }
        }
        true
    }

    pub(super) fn cursor_class(self) -> Option<&'static str> {
        let hold = *self.hold.read();
        match hold.gesture {
            ObjectGesture::Move { .. } => Some("editor-viewport--move"),
            ObjectGesture::Scale { .. } => Some("editor-viewport--resize-nwse"),
            ObjectGesture::Turn { .. } => Some("editor-viewport--rotate"),
            ObjectGesture::Idle | ObjectGesture::Marquee { .. } => hold.hover,
        }
    }

    /// O documento com a prévia e a caixa da seleção; `None` quando a camada
    /// ativa não tem objetos.
    pub(super) fn shown(
        self,
        editing: Signal<Option<MapEditing>>,
        document: Option<Rc<MapDocument>>,
    ) -> Option<(Option<Rc<MapDocument>>, Option<SelectionView>)> {
        let gesture = self.hold.read().gesture;
        let guard = editing.read();
        let state = guard
            .as_ref()
            .filter(|state| !state.active_objects().is_empty())?;
        let layer = layer_selection(state);
        let preview = gesture.preview(layer);
        let shown = ObjectLayerSelection {
            objects: preview.as_deref().unwrap_or(layer.objects),
            ..layer
        };
        let object_frame = shown.frame_corners();
        let document = match (document, preview) {
            (Some(document), Some(objects)) => {
                Some(previewed(document, state.active_layer(), objects))
            }
            (document, _) => document,
        };
        let view = SelectionView {
            marquee: gesture.marquee(),
            object_frame,
            ..SelectionView::default()
        };
        let visible = view.object_frame.is_some() || view.marquee.is_some();
        Some((document, visible.then_some(view)))
    }
}
