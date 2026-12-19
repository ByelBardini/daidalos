//! O cartão da nota ligado à tela: o rascunho do texto, quando ele vira
//! comando, onde o cartão fica e para onde o foco volta quando ele fecha.

use std::rc::Rc;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{NoteId, numbered_notes};
use dioxus::prelude::*;

use super::view_state::ViewState;
use crate::editor::frame::{NOTE_CARD_WIDTH_PX, NoteCard, NoteCardEvent};
use crate::editor::map_editing::MapEditing;
use crate::editor::note_draft::{DraftStep, NoteDraft, PinLook, card_corner, restyle};
use crate::editor::note_gesture::remove_note;

/// A altura usada para posicionar o cartão antes de ele ser medido.
const CARD_HEIGHT_ESTIMATE_PX: f32 = 300.0;

fn execute(mut editing: Signal<Option<MapEditing>>, command: EditCommand) {
    let mut guard = editing.write();
    let refused = guard.as_mut().map(|state| state.execute(command));
    if let Some(Err(error)) = refused {
        tracing::warn!(%error, "note card change refused");
    }
}

fn selected_note(editing: Signal<Option<MapEditing>>) -> Option<NoteId> {
    editing.peek().as_ref().and_then(MapEditing::note_selection)
}

/// O rascunho do cartão e o foco dele. Vive na moldura e vai por contexto a
/// quem precisa: o viewport, o gesto das notas e a guarda da saída. Os sinais
/// são `Copy`.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct NoteLink {
    editing: Signal<Option<MapEditing>>,
    draft: Signal<Option<NoteDraft>>,
    /// A nota recém-criada, cujo campo pega o foco ao montar.
    focus: Signal<Option<NoteId>>,
    frame: Signal<Option<Rc<MountedData>>>,
    refocus: Callback<()>,
    /// A nota que a lista seleciona junto com a troca de ferramenta.
    jumped: Signal<Option<NoteId>>,
}

impl NoteLink {
    pub(super) fn use_provide(editing: Signal<Option<MapEditing>>) -> Self {
        let frame = use_signal(|| None::<Rc<MountedData>>);
        // Callback da moldura: a tarefa não pode morrer com o cartão que fecha.
        let refocus = use_callback(move |()| {
            spawn(focus_frame(frame.peek().clone()));
        });
        let draft = use_signal(|| None);
        let focus = use_signal(|| None);
        let jumped = use_signal(|| None);
        let link = use_context_provider(|| Self {
            editing,
            draft,
            focus,
            frame,
            refocus,
            jumped,
        });
        link.use_commit_when_the_note_is_left();
        link
    }

    /// Trocar de nota, de ferramenta ou de camada tira a nota da seleção sem
    /// passar pelo campo: o texto dela é gravado aqui.
    fn use_commit_when_the_note_is_left(self) {
        use_effect(move || {
            let selected = self
                .editing
                .read()
                .as_ref()
                .and_then(MapEditing::note_selection);
            let drafted = self.draft.peek().as_ref().map(|draft| draft.id);
            if drafted.is_some() && drafted != selected {
                self.commit();
            }
        });
    }

    /// A moldura montou: guarda o elemento e dá o foco a ela, sem o qual nada
    /// recebe o keydown.
    pub(super) fn frame_mounted(mut self, event: &MountedEvent) {
        self.frame.set(Some(event.data()));
        self.refocus.call(());
    }

    /// O campo da nota `id` pega o foco quando o cartão dela montar.
    pub(super) fn focus_text_of(mut self, id: NoteId) {
        self.focus.set(Some(id));
    }

    /// A troca de ferramenta que vem agora não derruba a seleção de `id`.
    pub(super) fn keep_through_the_tool_switch(mut self, id: NoteId) {
        self.jumped.set(Some(id));
    }

    /// Consome a nota a manter na troca de ferramenta.
    pub(super) fn take_jumped(mut self) -> Option<NoteId> {
        let jumped = *self.jumped.peek();
        if jumped.is_some() {
            self.jumped.set(None);
        }
        jumped
    }

    /// Grava o rascunho como um passo de undo; `false` quando o texto não
    /// cabe numa nota (o rascunho fica).
    pub(super) fn commit(mut self) -> bool {
        let step = {
            let draft = self.draft.peek();
            let editing = self.editing.peek();
            let pending = draft.as_ref().zip(editing.as_ref());
            let Some((draft, state)) = pending else {
                return true;
            };
            draft.step(state.document())
        };
        if step == DraftStep::TooLong {
            return false;
        }
        self.draft.set(None);
        if let DraftStep::Replace(command) = step {
            execute(self.editing, command);
        }
        true
    }

    /// Esquece o que foi digitado e não gravado.
    pub(super) fn drop_draft(mut self) {
        if self.draft.peek().is_some() {
            self.draft.set(None);
        }
    }

    /// Um clique no mapa: grava o rascunho; `true` quando o cartão aberto
    /// segura o clique por ter texto que não cabe.
    pub(super) fn holds_press(self) -> bool {
        let fits = self.commit();
        let drafted = self.draft.peek().as_ref().map(|draft| draft.id);
        !fits && drafted == selected_note(self.editing)
    }

    fn typed(mut self, text: String) {
        let target = self
            .editing
            .peek()
            .as_ref()
            .and_then(|state| Some((state.active_layer()?, state.note_selection()?)));
        let Some((layer, id)) = target else { return };
        self.draft.set(Some(NoteDraft { layer, id, text }));
    }

    fn close(self) {
        if !self.commit() {
            return;
        }
        self.deselect();
    }

    fn deselect(self) {
        let mut editing = self.editing;
        if let Some(state) = editing.write().as_mut() {
            state.clear_selection();
        }
        self.refocus.call(());
    }

    fn remove(self) {
        self.drop_draft();
        let command = self
            .editing
            .peek()
            .as_ref()
            .and_then(|state| remove_note(state.active_layer()?, state.note_selection()));
        if let Some(command) = command {
            execute(self.editing, command);
        }
        self.refocus.call(());
    }

    fn restyle(self, look: PinLook) {
        self.commit();
        let command = self.editing.peek().as_ref().and_then(|state| {
            let id = state.note_selection()?;
            let note = state.active_notes().iter().find(|note| note.id == id)?;
            restyle(state.active_layer()?, note, look)
        });
        if let Some(command) = command {
            execute(self.editing, command);
        }
    }

    fn on_event(self, event: NoteCardEvent) {
        match event {
            NoteCardEvent::Typed(text) => self.typed(text),
            NoteCardEvent::Left => {
                self.commit();
            }
            NoteCardEvent::Close => self.close(),
            NoteCardEvent::Discard => {
                self.drop_draft();
                self.deselect();
            }
            NoteCardEvent::Remove => self.remove(),
            NoteCardEvent::Icon(icon) => self.restyle(PinLook::Icon(icon)),
            NoteCardEvent::Color(color) => self.restyle(PinLook::Color(color)),
        }
    }
}

async fn focus_frame(frame: Option<Rc<MountedData>>) {
    let Some(frame) = frame else { return };
    if let Err(error) = frame.set_focus(true).await {
        tracing::warn!(?error, "editor frame did not take the focus");
    }
}

/// O cartão da nota selecionada, ao lado do pino dela; sem nota selecionada,
/// nada.
#[component]
pub(super) fn NoteCardLayer(link: NoteLink, view: ViewState) -> Element {
    let selected = link
        .editing
        .read()
        .as_ref()
        .and_then(MapEditing::note_selection);
    rsx! {
        // A chave troca o componente junto com a nota: campo, foco e seletor
        // de cor não passam de uma para a outra.
        for id in selected {
            SelectedNoteCard { key: "{id:?}", id, link, view }
        }
    }
}

#[component]
fn SelectedNoteCard(id: NoteId, link: NoteLink, view: ViewState) -> Element {
    let mut height = use_signal(|| CARD_HEIGHT_ESTIMATE_PX);
    let guard = link.editing.read();
    let Some(state) = guard.as_ref() else {
        return rsx! {};
    };
    let numbered = numbered_notes(state.document());
    let Some(found) = numbered.iter().find(|numbered| numbered.note.id == id) else {
        return rsx! {};
    };
    let note = found.note.clone();
    let Ok(pin) = (view.camera)().world_to_screen(note.position) else {
        return rsx! {};
    };
    let card = (NOTE_CARD_WIDTH_PX, height());
    let corner = card_corner((pin.x(), pin.y()), (view.size)().sides(), card);
    let draft = link.draft.read();
    let typed = draft.as_ref().filter(|draft| draft.id == id);
    let text = typed.map_or_else(|| note.text.as_str().to_owned(), |draft| draft.text.clone());
    let mut focus = link.focus;
    rsx! {
        NoteCard {
            number: u32::try_from(found.number).unwrap_or(u32::MAX),
            note,
            text,
            corner,
            focus: focus() == Some(id),
            on_focused: move |()| focus.set(None),
            on_height: move |measured: f64| {
                if let Some(measured) = pixels(measured) {
                    height.set(measured);
                }
            },
            on_event: move |event| link.on_event(event),
        }
    }
}

/// A altura medida em `f32`, pelo pixel inteiro (sem cast que trunque).
fn pixels(measured: f64) -> Option<f32> {
    let rounded = measured.round();
    if !(0.0..=f64::from(u16::MAX)).contains(&rounded) {
        return None;
    }
    format!("{rounded}").parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_measured_height_is_taken_by_the_whole_pixel() {
        assert_eq!(pixels(312.6), Some(313.0));
    }

    #[test]
    fn a_height_that_is_not_a_size_is_refused() {
        for measured in [f64::NAN, f64::INFINITY, -4.0] {
            assert_eq!(pixels(measured), None, "{measured}");
        }
    }
}
