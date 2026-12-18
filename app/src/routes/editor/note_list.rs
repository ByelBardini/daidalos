//! A seção Notas ligada à tela: as linhas saem do documento; o clique centra a
//! câmera e abre o cartão, o arraste vira `MoveNote`.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{Layer, LayerId, MapDocument, NoteId, numbered_notes};
use daidalos_core::geometry::WorldPoint;
use dioxus::prelude::*;

use super::note_events::NoteLink;
use super::view_state::ViewState;
use crate::editor::frame::{NoteRow, NotesPanelEvent};
use crate::editor::map_editing::{LayerKind, MapEditing};
use crate::editor::tool::EditorTool;

/// O que a seção recebe: as linhas (`None` sem camada de Notas) e o tratador.
pub(super) struct NoteList {
    pub(super) rows: Option<Vec<NoteRow>>,
    pub(super) on_event: EventHandler<NotesPanelEvent>,
}

/// As linhas do mapa em edição e o que o clique e o arraste fazem nele.
pub(super) fn use_note_list(
    editing: Signal<Option<MapEditing>>,
    active: Signal<EditorTool>,
    view: ViewState,
    stopped: bool,
) -> NoteList {
    let link = use_context::<NoteLink>();
    let screen = NoteScreen {
        editing,
        active,
        view,
        link,
    };
    let on_event = use_callback(move |event| match event {
        NotesPanelEvent::Open(id) => screen.open(id, stopped),
        NotesPanelEvent::Move {
            layer,
            id,
            to_index,
        } if !stopped => screen.execute(EditCommand::MoveNote {
            layer,
            id,
            to_index,
        }),
        NotesPanelEvent::Move { .. } => {}
    });
    let guard = editing.read();
    let rows = guard.as_ref().and_then(|state| note_rows(state, stopped));
    NoteList { rows, on_event }
}

/// Onde está a nota clicada.
struct Found {
    layer: LayerId,
    position: WorldPoint,
    locked: bool,
}

/// O que o clique na lista mexe na moldura. Os sinais são `Copy`.
#[derive(Clone, Copy)]
struct NoteScreen {
    editing: Signal<Option<MapEditing>>,
    active: Signal<EditorTool>,
    view: ViewState,
    link: NoteLink,
}

impl NoteScreen {
    /// Centra a câmera no pino e, se a camada aceita edição, seleciona a nota.
    fn open(self, id: NoteId, stopped: bool) {
        // Texto longo demais fica no rascunho; o cartão troca assim mesmo.
        self.link.commit();
        let Some(found) = self.find(id) else { return };
        self.center_on(found.position);
        if !found.locked && !stopped {
            self.select(found.layer, id);
        }
    }

    fn find(self, id: NoteId) -> Option<Found> {
        let guard = self.editing.peek();
        let document = guard.as_ref()?.document();
        let numbered = numbered_notes(document);
        let found = numbered.iter().find(|numbered| numbered.note.id == id)?;
        Some(Found {
            layer: found.layer,
            position: found.note.position,
            locked: document.layer(found.layer)?.locked(),
        })
    }

    fn center_on(mut self, position: WorldPoint) {
        let size = *self.view.size.peek();
        let camera = *self.view.camera.peek();
        match camera.centered_on(position, size) {
            Ok(centered) => self.view.camera.set(centered),
            Err(error) => tracing::warn!(%error, "camera kept as it was"),
        }
    }

    /// Ativa a camada e seleciona a nota; fora da Selecionar e da Nota, passa
    /// à Selecionar.
    fn select(mut self, layer: LayerId, id: NoteId) {
        if !matches!(*self.active.peek(), EditorTool::Select | EditorTool::Note) {
            self.link.keep_through_the_tool_switch(id);
            self.active.set(EditorTool::Select);
        }
        if let Some(state) = self.editing.write().as_mut() {
            state.set_active_layer(layer);
            state.select_note(id);
        }
    }

    fn execute(mut self, command: EditCommand) {
        let mut guard = self.editing.write();
        let refused = guard.as_mut().map(|state| state.execute(command));
        if let Some(Err(error)) = refused {
            tracing::warn!(%error, "note move refused");
        }
    }
}

/// As linhas da seção, em ordem de número: as notas das camadas de Notas
/// visíveis. `None` sem camada de Notas (a seção não aparece).
pub(super) fn note_rows(state: &MapEditing, stopped: bool) -> Option<Vec<NoteRow>> {
    let document = state.document();
    let mut layers = document.layers().iter();
    if !layers.any(|layer| LayerKind::of(layer) == LayerKind::Notes) {
        return None;
    }
    let selected = state.note_selection();
    let numbered = numbered_notes(document).into_iter();
    let rows = numbered.filter_map(|numbered| {
        let layer = visible_layer(document, numbered.note.id)?;
        let notes = layer.notes();
        let index = notes.iter().position(|note| note.id == numbered.note.id)?;
        Some(NoteRow {
            id: numbered.note.id,
            layer: numbered.layer,
            index,
            number: numbered.number,
            color: numbered.note.color,
            line: first_line(numbered.note.text.as_str()),
            movable: !stopped && !layer.locked(),
            selected: selected == Some(numbered.note.id),
        })
    });
    Some(rows.collect())
}

fn visible_layer(document: &MapDocument, id: NoteId) -> Option<&Layer> {
    let mut layers = document.layers().iter().filter(|layer| layer.visible());
    layers.find(|layer| layer.notes().iter().any(|note| note.id == id))
}

/// A primeira linha escrita de `text`, com "…" quando há mais depois dela.
fn first_line(text: &str) -> Option<String> {
    let mut lines = text.trim().lines();
    let first = lines.next()?.trim_end();
    let more = if lines.next().is_some() { "…" } else { "" };
    Some(format!("{first}{more}"))
}

#[cfg(test)]
mod tests;
