//! A seleção no viewport: o gesto da ferramenta Selecionar em curso, o
//! cursor parado sobre a seleção, a prévia de mover/redimensionar (o
//! documento com as formas novas) e as teclas da seleção. Numa camada de
//! Paredes, de Objetos, de Iluminação ou de Notas, o gesto delas; o das Notas
//! é também o da ferramenta Nota.

use std::rc::Rc;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{AreaFill, LayerId, MapDocument};
use daidalos_core::geometry::WorldRect;
use dioxus::prelude::*;

use super::DrawPointer;
use super::light_selection::{LightingPointer, apply_lighting_action};
use super::note_gesture::{NotePointer, remove_selected_note};
use super::object_gesture::{ObjectPointer, apply_object_action};
use super::wall_gesture::{self, WallPointer, WallTrack};
use crate::editor::grouping::isolate_at;
use crate::editor::light_selection::LightingAction;
use crate::editor::map_editing::MapEditing;
use crate::editor::object_selection::ObjectAction;
use crate::editor::selection_gesture::{
    LayerSelection, SelectionCursor, SelectionGesture, SelectionKey, SelectionRelease,
    remove_selected,
};
use crate::editor::vertex_editing::VertexRefusal;
use crate::editor::viewport::SelectionView;

/// Del/Backspace apagam a seleção (só com a camada aceitando edição,
/// `editable`) e Esc a limpa. Sem seleção a tecla não é da seleção (`false`).
fn apply_selection_key(
    mut editing: Signal<Option<MapEditing>>,
    key: SelectionKey,
    editable: bool,
) -> bool {
    let mut guard = editing.write();
    let Some(state) = guard.as_mut().filter(|state| state.has_selection()) else {
        return false;
    };
    match key {
        SelectionKey::Clear => state.clear_selection(),
        SelectionKey::Delete if editable => {
            let command = state.active_layer().and_then(|layer| {
                let walls = wall_gesture::removal(state, layer);
                walls.or_else(|| remove_selected(layer, state.selection()))
            });
            let refused = command.map(|command| state.execute(command));
            if let Some(Err(error)) = refused {
                tracing::warn!(%error, "removing the selection refused");
            }
        }
        SelectionKey::Delete => return false,
    }
    true
}

/// Lê a camada ativa de `state` e a seleção dela; sem camada ativa, `None`.
fn with_active_layer<T>(
    state: &MapEditing,
    read: impl FnOnce(LayerId, LayerSelection<'_>) -> T,
) -> Option<T> {
    let id = state.active_layer()?;
    let shapes = state.document().layer(id)?.shapes();
    let selected = state.selection();
    Some(read(id, LayerSelection { shapes, selected }))
}

/// O documento com as formas como na prévia (a forma original some
/// até soltar); recusa do core → o documento como está.
fn previewed(document: Rc<MapDocument>, layer: LayerId, shapes: Vec<AreaFill>) -> Rc<MapDocument> {
    let mut copy = (*document).clone();
    match (EditCommand::ReplaceShapes { layer, shapes }).apply(&mut copy) {
        Ok(_) => Rc::new(copy),
        Err(error) => {
            tracing::warn!(%error, "selection preview refused");
            document
        }
    }
}

/// O gesto da ferramenta Selecionar em curso e o cursor parado sobre a
/// seleção. Os sinais são `Copy`.
#[derive(Clone, Copy, PartialEq)]
pub(in crate::routes::editor) struct SelectionState {
    gesture: Signal<SelectionGesture>,
    hover: Signal<Option<SelectionCursor>>,
    walls: WallPointer,
    objects: ObjectPointer,
    lighting: LightingPointer,
    notes: NotePointer,
}

impl SelectionState {
    pub(in crate::routes::editor) fn use_new(editing: Signal<Option<MapEditing>>) -> Self {
        Self {
            gesture: use_signal(SelectionGesture::default),
            hover: use_signal(|| None),
            walls: WallPointer::use_new(),
            objects: ObjectPointer::use_new(),
            lighting: LightingPointer::use_new(),
            notes: NotePointer::use_new(editing),
        }
    }

    /// Desiste do gesto (o documento não muda) e esquece o cursor.
    pub(super) fn cancel(mut self) {
        self.walls.cancel();
        self.objects.cancel();
        self.lighting.cancel();
        self.notes.cancel();
        if *self.gesture.peek() != SelectionGesture::Idle {
            self.gesture.set(SelectionGesture::Idle);
        }
        if self.hover.peek().is_some() {
            self.hover.set(None);
        }
    }

    /// A tecla da seleção: Esc no arraste de um vértice desiste dele, Del com
    /// um vértice clicado o apaga; o resto vale para a seleção inteira.
    pub(in crate::routes::editor) fn key(
        self,
        mut editing: Signal<Option<MapEditing>>,
        key: SelectionKey,
        editable: bool,
    ) -> bool {
        let used = match key {
            SelectionKey::Clear => {
                self.notes.escape();
                self.walls.escape()
            }
            SelectionKey::Delete if editable => {
                apply_object_action(editing, None, ObjectAction::Delete)
                    || apply_lighting_action(editing, None, LightingAction::Delete)
                    || remove_selected_note(editing)
                    || {
                        let mut guard = editing.write();
                        guard
                            .as_mut()
                            .is_some_and(|state| self.walls.remove_vertex(state))
                    }
            }
            SelectionKey::Delete => false,
        };
        used || apply_selection_key(editing, key, editable)
    }

    /// O botão esquerdo desceu com a ferramenta Nota.
    pub(super) fn press_note_tool(self, editing: Signal<Option<MapEditing>>, mouse: DrawPointer) {
        self.notes.press(editing, mouse, true);
    }

    /// Se há um pino apertado (o cartão sai da frente até soltar).
    pub(super) fn holds_a_pin(self) -> bool {
        self.notes.holds_a_pin()
    }

    /// O duplo clique da Selecionar.
    pub(super) fn double_click(self, mut editing: Signal<Option<MapEditing>>, mouse: DrawPointer) {
        let isolated = wall_gesture::reach(mouse).is_some_and(|(point, margin)| {
            let mut guard = editing.write();
            let state = guard.as_mut();
            state.is_some_and(|state| isolate_at(state, point, margin))
        });
        if !isolated {
            self.walls.double_click(editing, mouse);
        }
    }

    /// A recusa de vértice que o rodapé mostra.
    pub(in crate::routes::editor) fn refusal(
        self,
        editing: Signal<Option<MapEditing>>,
    ) -> Option<VertexRefusal> {
        let guard = editing.read();
        let state = guard.as_ref().filter(|state| state.has_selection())?;
        self.walls.refusal(state.revision())
    }

    /// O botão esquerdo desceu em `at`: alça, forma ou vazio.
    pub(super) fn press(
        mut self,
        mut editing: Signal<Option<MapEditing>>,
        mouse: DrawPointer,
        shift: bool,
    ) {
        if self.notes.press(editing, mouse, false)
            || self.objects.press(editing, mouse, shift)
            || self.walls.press(editing, mouse, shift)
            || self.lighting.press(editing, mouse, shift)
        {
            return;
        }
        let Ok(point) = mouse.camera.screen_to_world(mouse.at) else {
            return;
        };
        let pressed = editing.peek().as_ref().and_then(|state| {
            with_active_layer(state, |_, layer| {
                let handle = layer.handle_under(mouse.camera, mouse.at);
                SelectionGesture::press(layer, point, handle, shift)
            })
        });
        let Some((gesture, selection)) = pressed else {
            return;
        };
        self.gesture.set(gesture);
        let Some(selection) = selection else { return };
        if let Some(state) = editing.write().as_mut() {
            state.select(selection);
        }
    }

    /// O cursor foi a `at`: estica o gesto ou, parado, troca o cursor.
    pub(super) fn track(
        mut self,
        editing: Signal<Option<MapEditing>>,
        mouse: DrawPointer,
        modifiers: Modifiers,
    ) {
        let shift = modifiers.shift();
        if self.notes.track(editing, mouse)
            || self.objects.track(editing, mouse, modifiers.alt())
            || self.lighting.track(editing, mouse, shift)
        {
            return;
        }
        if let WallTrack::Cursor(cursor) = self.walls.track(editing, mouse) {
            self.point_at(cursor);
            return;
        }
        let Ok(point) = mouse.camera.screen_to_world(mouse.at) else {
            return;
        };
        if *self.gesture.peek() != SelectionGesture::Idle {
            if let Err(error) = self.gesture.write().drag(point, mouse.snap, shift) {
                tracing::warn!(%error, "selection drag outside the world");
            }
            return;
        }
        let hover = editing.peek().as_ref().and_then(|state| {
            with_active_layer(state, |_, layer| {
                layer.hover_cursor(point, layer.handle_under(mouse.camera, mouse.at))
            })
        });
        self.point_at(hover.flatten());
    }

    /// Guarda o cursor parado, sem redesenhar quando é o mesmo.
    fn point_at(mut self, cursor: Option<SelectionCursor>) {
        if *self.hover.peek() != cursor {
            self.hover.set(cursor);
        }
    }

    /// O botão subiu: o comando de mover/redimensionar ou a seleção da caixa.
    pub(super) fn release(mut self, mut editing: Signal<Option<MapEditing>>) {
        if self.notes.release(editing)
            || self.objects.release(editing)
            || self.walls.release(editing)
            || self.lighting.release(editing)
        {
            return;
        }
        let gesture = self.gesture.take();
        let outcome = editing.peek().as_ref().and_then(|state| {
            with_active_layer(state, |layer, selection| gesture.release(layer, selection))
        });
        let Some(outcome) = outcome.flatten() else {
            return;
        };
        let mut guard = editing.write();
        let Some(state) = guard.as_mut() else { return };
        match outcome {
            SelectionRelease::Select(ids) => state.select(ids),
            SelectionRelease::Command(command) => {
                if let Err(error) = state.execute(command) {
                    tracing::warn!(%error, "selection change refused");
                }
            }
        }
    }

    /// A classe do cursor: a do gesto em curso ou a do cursor parado.
    pub(super) fn cursor_class(self) -> Option<&'static str> {
        let cursor = self.gesture.read().cursor().or_else(|| (self.hover)());
        let shapes = cursor.map(SelectionCursor::class);
        shapes
            .or_else(|| self.objects.cursor_class())
            .or_else(|| self.lighting.cursor_class())
            .or_else(|| self.notes.cursor_class())
    }

    /// O documento a desenhar (com a prévia de mover/redimensionar) e a
    /// seleção no viewport.
    pub(super) fn shown(
        self,
        editing: Signal<Option<MapEditing>>,
        document: Option<Rc<MapDocument>>,
    ) -> (Option<Rc<MapDocument>>, Option<SelectionView>) {
        if let Some(shown) = self.notes.shown(editing, document.clone()) {
            return shown;
        }
        if let Some(shown) = self.objects.shown(editing, document.clone()) {
            return shown;
        }
        if let Some(shown) = self.walls.shown(editing, document.clone()) {
            return shown;
        }
        if let Some(shown) = self.lighting.shown(editing, document.clone()) {
            return shown;
        }
        let gesture = *self.gesture.read();
        let guard = editing.read();
        let read = guard.as_ref().and_then(|state| {
            with_active_layer(state, |id, layer| {
                (id, gesture.preview(layer), layer.bounds())
            })
        });
        let Some((layer, preview, bounds)) = read else {
            return (document, None);
        };
        let moved_bounds = preview.as_ref().and_then(|changes| {
            let boxes = changes.iter().map(AreaFill::bounds);
            boxes.reduce(WorldRect::union)
        });
        let document = match (document, preview) {
            (Some(document), Some(changes)) => Some(previewed(document, layer, changes)),
            (document, _) => document,
        };
        let view = SelectionView {
            bounds: moved_bounds.or(bounds),
            marquee: gesture.marquee(),
            resizable: true,
            ..SelectionView::default()
        };
        let visible = view.bounds.is_some() || view.marquee.is_some();
        (document, visible.then_some(view))
    }
}
