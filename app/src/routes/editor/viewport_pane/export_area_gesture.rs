//! O modo de marcar a área ligado à tela: enquanto há rascunho, o botão
//! esquerdo é dele, a barra toma o lugar da barra de estilo e a vista continua
//! navegando. Quem entra e sai do modo é `export_events`.

use daidalos_core::document::ExportArea;
use dioxus::prelude::*;

use super::DrawPointer;
use crate::editor::export_area_gesture::ExportAreaDraft;
use crate::editor::frame::{ExportAreaBar, ExportAreaBarAction};
use crate::editor::selection_gesture::SelectionCursor;

/// O modo de marcar: `None` fora dele.
#[derive(Clone, Copy, PartialEq)]
pub(in super::super) struct AreaMarking {
    draft: Signal<Option<ExportAreaDraft>>,
    on_action: Callback<ExportAreaBarAction>,
}

impl AreaMarking {
    pub(in super::super) fn new(
        draft: Signal<Option<ExportAreaDraft>>,
        on_action: Callback<ExportAreaBarAction>,
    ) -> Self {
        Self { draft, on_action }
    }

    pub(super) fn draft(self) -> Option<ExportAreaDraft> {
        *self.draft.read()
    }

    /// Esc: desiste do arraste; sem arraste, sai do modo.
    pub(in super::super) fn escape(self) {
        let mut cancelled = false;
        self.change(|draft| cancelled = draft.cancel_drag());
        if !cancelled {
            self.on_action.call(ExportAreaBarAction::Cancel);
        }
    }

    /// Aplica `change` ao rascunho e só redesenha se ele mudou; `false` fora do
    /// modo.
    fn change(mut self, change: impl FnOnce(&mut ExportAreaDraft)) -> bool {
        let Some(before) = *self.draft.peek() else {
            return false;
        };
        let mut after = before;
        change(&mut after);
        if after != before {
            self.draft.set(Some(after));
        }
        true
    }

    /// Só o botão esquerdo desenha; os outros não passam às ferramentas.
    pub(super) fn press(self, primary: bool, mouse: DrawPointer) -> bool {
        self.change(|draft| {
            if primary {
                draft.press(mouse.camera, mouse.at);
            }
        })
    }

    pub(super) fn track(self, mouse: DrawPointer) -> bool {
        self.change(|draft| draft.track(mouse.camera, mouse.at))
    }

    pub(super) fn release(self) -> bool {
        self.change(ExportAreaDraft::release)
    }

    /// As classes do `main` no modo: a cruz, ou a seta da alça.
    pub(super) fn cursor_class(draft: ExportAreaDraft) -> &'static str {
        draft.handle().map_or("editor-viewport--marking", |handle| {
            SelectionCursor::Resize(handle).class()
        })
    }

    pub(super) fn bar(self, area: Option<ExportArea>) -> Element {
        rsx! { ExportAreaBar { area, on_action: self.on_action } }
    }
}
