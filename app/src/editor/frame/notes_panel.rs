//! A seção "Notas" (telas `#notas` e `#notas-vazio`): uma linha por nota, em
//! ordem de número, que leva ao pino e se arrasta para reordenar. A seção só
//! emite [`NotesPanelEvent`]: quem a monta move a câmera e grava o comando.

use daidalos_core::document::{Color, LayerId, NoteId};
use dioxus::prelude::*;

use crate::components::PanelSection;
use crate::i18n::use_translator;

/// Uma linha da lista: o que ela mostra de uma nota.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::NoteRow;
/// use daidalos_core::document::{Color, LayerId, NoteId};
/// use uuid::Uuid;
///
/// let row = NoteRow {
///     id: NoteId::from_uuid(Uuid::from_u128(1)),
///     layer: LayerId::FIFTH,
///     index: 0,
///     number: 1,
///     color: Color::rgb(0xd8, 0xb2, 0x5a),
///     line: None,
///     movable: true,
///     selected: false,
/// };
/// assert_eq!(row.number, 1);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteRow {
    /// A nota.
    pub id: NoteId,
    /// A camada dela.
    pub layer: LayerId,
    /// A posição dela dentro da camada (o destino do arraste).
    pub index: usize,
    /// O número do pino.
    pub number: usize,
    /// A cor do selo.
    pub color: Color,
    /// A primeira linha do texto; `None` sem texto.
    pub line: Option<String>,
    /// Se a linha se arrasta (camada destravada e edição de pé).
    pub movable: bool,
    /// Se é a nota selecionada.
    pub selected: bool,
}

/// O que o usuário pediu na lista.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::NotesPanelEvent;
/// use daidalos_core::document::NoteId;
/// use uuid::Uuid;
///
/// let open = NotesPanelEvent::Open(NoteId::from_uuid(Uuid::from_u128(1)));
/// assert_eq!(open.clone(), open);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotesPanelEvent {
    /// Ir ao pino da nota.
    Open(NoteId),
    /// Levar a nota para `to_index` dentro da camada dela.
    Move {
        /// A camada.
        layer: LayerId,
        /// A nota arrastada.
        id: NoteId,
        /// A posição final na camada.
        to_index: usize,
    },
}

/// A seção "Notas" com `rows`, já na ordem dos números.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::NotesPanel;
/// use daidalos_app::i18n::Translator;
/// use dioxus::prelude::*;
///
/// let mut dom = VirtualDom::new(|| rsx! { NotesPanel { rows: Vec::new() } });
/// dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// dom.rebuild_in_place();
/// assert!(dioxus_ssr::render(&dom).contains("Nenhuma nota neste mapa."));
/// ```
#[component]
pub fn NotesPanel(
    rows: Vec<NoteRow>,
    #[props(default)] on_event: Option<EventHandler<NotesPanelEvent>>,
) -> Element {
    let translator = use_translator();
    let dragged = use_signal(|| None::<NoteRow>);
    rsx! {
        div { class: "notes-panel",
            PanelSection { title: translator.tr("editor-panel-notes"),
                if rows.is_empty() {
                    p { class: "panel-empty", {translator.tr("editor-notes-empty")} }
                    p { class: "panel-empty panel-empty--detail", {translator.tr("editor-notes-empty-detail")} }
                } else {
                    ul { class: "notes-list", aria_label: translator.tr("editor-notes-list"),
                        for row in rows {
                            NoteItem { key: "{row.id:?}", row, dragged, on_event }
                        }
                    }
                }
            }
        }
    }
}

/// Uma linha: o selo com o número e a primeira linha do texto.
#[component]
fn NoteItem(
    row: NoteRow,
    dragged: Signal<Option<NoteRow>>,
    on_event: Option<EventHandler<NotesPanelEvent>>,
) -> Element {
    let translator = use_translator();
    let emit = move |event: NotesPanelEvent| {
        if let Some(on_event) = on_event {
            on_event.call(event);
        }
    };
    let (id, movable) = (row.id, row.movable);
    let (held, target) = (row.clone(), row.clone());
    let (class, text) = match row.line {
        Some(line) => ("notes-row__text", line),
        None => (
            "notes-row__text notes-row__text--empty",
            translator.tr("editor-notes-untitled"),
        ),
    };
    rsx! {
        li {
            draggable: movable.to_string(),
            "data-note-item": "{row.number}",
            ondragstart: move |_| dragged.set(movable.then(|| held.clone())),
            ondragend: move |_| dragged.set(None),
            ondragover: move |event: DragEvent| event.prevent_default(),
            ondrop: move |event: DragEvent| {
                event.prevent_default();
                let moved = dragged.take().and_then(|from| move_onto(&from, &target));
                if let Some(moved) = moved {
                    emit(moved);
                }
            },
            button {
                class: "notes-row",
                r#type: "button",
                "data-note-row": "{row.number}",
                aria_current: row.selected.then_some("true"),
                onclick: move |_| emit(NotesPanelEvent::Open(id)),
                span { class: "notes-row__pin", style: "background: {row.color.to_hex()}", "{row.number}" }
                span { class, {text} }
            }
        }
    }
}

/// O que soltar `from` sobre `target` pede: nada entre camadas, sobre si
/// mesma ou numa camada que não se move.
fn move_onto(from: &NoteRow, target: &NoteRow) -> Option<NotesPanelEvent> {
    let allowed = from.layer == target.layer && from.id != target.id && target.movable;
    allowed.then_some(NotesPanelEvent::Move {
        layer: from.layer,
        id: from.id,
        to_index: target.index,
    })
}

#[cfg(test)]
mod tests;
