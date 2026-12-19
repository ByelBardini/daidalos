//! O grid ligado à tela: o botão do rodapé e o `#` mudam o mapa em edição por
//! um `SetGrid` (um passo de undo); o arraste do popover é só a prévia do
//! viewport.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::GridSettings;
use dioxus::prelude::*;

use crate::editor::frame::GridControl;
use crate::editor::map_editing::MapEditing;

/// A ligação do grid com o mapa em edição.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct GridLink {
    editing: Signal<Option<MapEditing>>,
    preview: Signal<Option<GridSettings>>,
    stopped: bool,
}

/// Com `stopped` (salvamento parado), nada muda o grid.
pub(super) fn use_grid_link(editing: Signal<Option<MapEditing>>, stopped: bool) -> GridLink {
    GridLink {
        editing,
        preview: use_signal(|| None),
        stopped,
    }
}

impl GridLink {
    /// O grid que o viewport desenha: a prévia do arraste ou o `saved`. O
    /// salvamento que para no meio do arraste trava o controle sem soltá-lo,
    /// então a prévia deixa de valer.
    pub(super) fn shown(self, saved: GridSettings) -> GridSettings {
        let preview = (self.preview)().filter(|_| !self.stopped);
        preview.unwrap_or(saved)
    }

    /// O controle do rodapé sobre `saved`, o grid do documento (`None` sem
    /// mapa).
    pub(super) fn control(self, saved: Option<GridSettings>) -> Element {
        let mut preview = self.preview;
        rsx! {
            GridControl {
                settings: saved,
                disabled: self.stopped,
                on_preview: move |next| preview.set(next),
                on_change: move |next| self.change(next),
            }
        }
    }

    /// Fica com o `#` (sem Ctrl, Alt nem Meta), que mostra ou oculta o grid.
    pub(super) fn takes_key(self, event: &KeyboardEvent) -> bool {
        let modifiers = event.modifiers();
        let hash = matches!(event.key(), Key::Character(text) if text == "#");
        if !hash || modifiers.ctrl() || modifiers.alt() || modifiers.meta() {
            return false;
        }
        self.toggle();
        true
    }

    fn toggle(self) {
        let guard = self.editing.peek();
        let Some(saved) = guard.as_ref().map(|state| state.document().grid()) else {
            return;
        };
        drop(guard);
        self.change(GridSettings {
            visible: !saved.visible,
            ..saved
        });
    }

    /// A recusa do core fica no log (o documento não muda).
    fn change(self, settings: GridSettings) {
        if self.stopped {
            return;
        }
        let mut editing = self.editing;
        let mut guard = editing.write();
        let Some(state) = guard.as_mut() else { return };
        if let Err(error) = state.execute(EditCommand::SetGrid { settings }) {
            tracing::warn!(%error, "grid change refused");
        }
    }
}
