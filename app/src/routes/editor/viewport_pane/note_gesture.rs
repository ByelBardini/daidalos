//! A ferramenta Nota e a Selecionar numa camada de Notas ligadas à tela: o
//! pino apertado, a prévia do arraste no documento desenhado, a moldura da
//! seleção e criar e apagar, cada gesto um passo de undo.

use std::rc::Rc;
use std::sync::Arc;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{LayerId, MapDocument, Note};
use daidalos_core::geometry::WorldPoint;
use dioxus::prelude::*;

use super::super::note_events::NoteLink;
use super::DrawPointer;
use crate::editor::map_editing::{LayerKind, MapEditing};
use crate::editor::note_gesture::{NoteGesture, new_note, note_under, remove_note};
use crate::editor::selection_gesture::SelectionCursor;
use crate::editor::viewport::SelectionView;
use crate::services::IdSource;

fn on_notes_layer(state: &MapEditing) -> bool {
    let layer = state.active_layer();
    let layer = layer.and_then(|id| state.document().layer(id));
    layer.is_some_and(|layer| LayerKind::of(layer) == LayerKind::Notes)
}

/// Põe uma nota em `position` na camada ativa e a seleciona, com o foco
/// pedido para o texto dela.
fn add_note(
    mut editing: Signal<Option<MapEditing>>,
    ids: &dyn IdSource,
    link: Option<NoteLink>,
    position: WorldPoint,
) {
    let mut guard = editing.write();
    let Some(state) = guard.as_mut() else { return };
    let Some(layer) = state.active_layer() else {
        return;
    };
    let note = new_note(ids.note_id(), position);
    let id = note.id;
    let notes = vec![note];
    match state.execute(EditCommand::AddNotes { layer, notes }) {
        Ok(()) => state.select_note(id),
        Err(error) => return tracing::warn!(%error, "note refused"),
    }
    drop(guard);
    if let Some(link) = link {
        link.focus_text_of(id);
    }
}

/// Apaga a nota selecionada; devolve se havia uma.
pub(super) fn remove_selected_note(mut editing: Signal<Option<MapEditing>>) -> bool {
    let command = editing
        .peek()
        .as_ref()
        .and_then(|state| remove_note(state.active_layer()?, state.note_selection()));
    let Some(command) = command else { return false };
    let mut guard = editing.write();
    let refused = guard.as_mut().map(|state| state.execute(command));
    if let Some(Err(error)) = refused {
        tracing::warn!(%error, "removing the note refused");
    }
    true
}

/// O documento com a nota onde o arraste a deixa; recusa do core → como está.
fn previewed(document: Rc<MapDocument>, layer: LayerId, note: Note) -> Rc<MapDocument> {
    let mut copy = (*document).clone();
    let notes = vec![note];
    match (EditCommand::ReplaceNotes { layer, notes }).apply(&mut copy) {
        Ok(_) => Rc::new(copy),
        Err(error) => {
            tracing::warn!(%error, "note preview refused");
            document
        }
    }
}

/// O pino apertado e se o cursor parado está sobre um. Os métodos com `bool`
/// devolvem `false` quando a camada ativa não é de Notas.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct NotePointer {
    gesture: Signal<Option<NoteGesture>>,
    hovering: Signal<bool>,
    place: Callback<WorldPoint>,
    link: Signal<Option<NoteLink>>,
}

impl NotePointer {
    /// O id vem da [`IdSource`] do contexto; sem ela, o clique não cria.
    pub(super) fn use_new(editing: Signal<Option<MapEditing>>) -> Self {
        let ids = use_hook(try_consume_context::<Arc<dyn IdSource>>);
        let link = use_hook(try_consume_context::<NoteLink>);
        let place = use_callback(move |position| {
            let Some(ids) = ids.as_deref() else {
                tracing::warn!("no id source; note not placed");
                return;
            };
            add_note(editing, ids, link, position);
        });
        Self {
            gesture: use_signal(|| None),
            hovering: use_signal(|| false),
            place,
            link: use_signal(move || link),
        }
    }

    /// Esc: desiste do arraste e do texto não gravado do cartão.
    pub(super) fn escape(self) {
        self.cancel();
        if let Some(link) = *self.link.peek() {
            link.drop_draft();
        }
    }

    pub(super) fn holds_a_pin(self) -> bool {
        self.gesture.read().is_some()
    }

    pub(super) fn cancel(mut self) {
        if self.gesture.peek().is_some() {
            self.gesture.set(None);
        }
        self.point_at(false);
    }

    /// O botão esquerdo desceu: num pino, seleciona e arma o arraste; no
    /// vazio, a Nota (`creates`) põe uma nota e a Selecionar limpa.
    pub(super) fn press(
        mut self,
        mut editing: Signal<Option<MapEditing>>,
        mouse: DrawPointer,
        creates: bool,
    ) -> bool {
        let pressed = {
            let guard = editing.peek();
            let Some(state) = guard.as_ref().filter(|state| on_notes_layer(state)) else {
                return false;
            };
            NoteGesture::press(
                state.active_notes(),
                mouse.camera,
                mouse.at,
                state.revision(),
            )
        };
        self.gesture.set(pressed);
        if let Some(gesture) = pressed {
            if let Some(state) = editing.write().as_mut() {
                state.select_note(gesture.id());
            }
        } else if !creates {
            if let Some(state) = editing.write().as_mut() {
                state.clear_selection();
            }
        } else if let Some(position) = mouse.world() {
            self.place.call(position);
        }
        true
    }

    pub(super) fn track(mut self, editing: Signal<Option<MapEditing>>, mouse: DrawPointer) -> bool {
        let guard = editing.peek();
        let Some(state) = guard.as_ref().filter(|state| on_notes_layer(state)) else {
            return false;
        };
        let held = *self.gesture.peek();
        let Some(mut gesture) = held else {
            self.point_at(note_under(state.active_notes(), mouse.camera, mouse.at).is_some());
            return true;
        };
        if let Err(error) = gesture.drag(mouse.camera, mouse.at, mouse.snap) {
            tracing::warn!(%error, "note drag outside the world");
        }
        if held != Some(gesture) {
            self.gesture.set(Some(gesture));
        }
        true
    }

    /// Guarda se há pino sob o cursor, sem redesenhar quando não mudou.
    fn point_at(mut self, hovering: bool) {
        if *self.hovering.peek() != hovering {
            self.hovering.set(hovering);
        }
    }

    pub(super) fn release(mut self, mut editing: Signal<Option<MapEditing>>) -> bool {
        let gesture = self.gesture.take();
        let outcome = {
            let guard = editing.peek();
            let Some(state) = guard.as_ref().filter(|state| on_notes_layer(state)) else {
                return false;
            };
            let moved = gesture.and_then(|held| held.moved(state.active_notes(), state.revision()));
            moved.zip(state.active_layer())
        };
        let Some((note, layer)) = outcome else {
            return true;
        };
        let notes = vec![note];
        let mut guard = editing.write();
        let refused = guard
            .as_mut()
            .map(|state| state.execute(EditCommand::ReplaceNotes { layer, notes }));
        if let Some(Err(error)) = refused {
            tracing::warn!(%error, "moving the note refused");
        }
        true
    }

    pub(super) fn cursor_class(self) -> Option<&'static str> {
        let dragging = self.gesture.read().is_some_and(|held| held.is_dragging());
        let moves = dragging || (self.hovering)();
        moves.then(|| SelectionCursor::Move.class())
    }

    /// O documento com a prévia do arraste e a moldura da nota selecionada;
    /// `None` quando a camada ativa não é de Notas.
    pub(super) fn shown(
        self,
        editing: Signal<Option<MapEditing>>,
        document: Option<Rc<MapDocument>>,
    ) -> Option<(Option<Rc<MapDocument>>, Option<SelectionView>)> {
        let gesture = *self.gesture.read();
        let guard = editing.read();
        let state = guard.as_ref().filter(|state| on_notes_layer(state))?;
        let layer = state.active_layer()?;
        let notes = state.active_notes();
        let moved = gesture.and_then(|held| held.moved(notes, state.revision()));
        let selected = state.note_selection();
        let shown = moved.as_ref().filter(|note| Some(note.id) == selected);
        let shown = shown.or_else(|| notes.iter().find(|note| Some(note.id) == selected));
        let view = shown.map(|note| SelectionView {
            note: Some(note.position),
            ..SelectionView::default()
        });
        let document = match (document, moved) {
            (Some(document), Some(note)) => Some(previewed(document, layer, note)),
            (document, _) => document,
        };
        Some((document, view))
    }
}
