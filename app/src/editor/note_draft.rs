//! O rascunho do texto de uma nota, sem UI: o que foi digitado no cartão e
//! ainda não entrou no documento, o comando em que ele vira e onde o cartão
//! fica em relação ao pino.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{Color, LayerId, MapDocument, Note, NoteIcon, NoteId, NoteText};

use crate::editor::note_gesture::PIN_HALF_PX;

#[cfg(test)]
mod tests;

/// Do pino ao cartão: passa da moldura de seleção (5 px) e do selo do número.
const CARD_GAP_PX: f32 = 20.0;
/// O quanto o cartão fica afastado das bordas do viewport.
const CARD_MARGIN_PX: f32 = 8.0;

/// Quantos caracteres `text` tem além do limite de uma nota.
pub(crate) fn excess_chars(text: &str) -> usize {
    text.chars().count().saturating_sub(NoteText::MAX_CHARS)
}

/// O texto digitado para a nota `id` da camada `layer`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct NoteDraft {
    pub(crate) layer: LayerId,
    pub(crate) id: NoteId,
    pub(crate) text: String,
}

/// O que fazer com um rascunho na hora de gravá-lo.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::large_enum_variant,
    reason = "o passo vive só até o comando entrar no histórico; boxar não paga a indireção"
)]
pub(crate) enum DraftStep {
    /// Texto igual ao do documento, ou a nota já não existe.
    Nothing,
    /// O texto não cabe numa nota: nenhum comando, o rascunho fica.
    TooLong,
    /// O passo de undo que guarda o texto.
    Replace(EditCommand),
}

impl NoteDraft {
    pub(crate) fn step(&self, document: &MapDocument) -> DraftStep {
        let layer = document.layer(self.layer);
        let note = layer.and_then(|layer| layer.notes().iter().find(|note| note.id == self.id));
        let Some(note) = note.filter(|note| note.text.as_str() != self.text) else {
            return DraftStep::Nothing;
        };
        let Ok(text) = NoteText::new(&self.text) else {
            return DraftStep::TooLong;
        };
        let notes = vec![Note {
            text,
            ..note.clone()
        }];
        let layer = self.layer;
        DraftStep::Replace(EditCommand::ReplaceNotes { layer, notes })
    }
}

/// O que o cartão muda na aparência do pino.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum PinLook {
    Icon(NoteIcon),
    Color(Color),
}

/// O passo de undo que dá `look` a `note`; `None` quando ela já está assim.
pub(crate) fn restyle(layer: LayerId, note: &Note, look: PinLook) -> Option<EditCommand> {
    let mut changed = note.clone();
    match look {
        PinLook::Icon(icon) => changed.icon = icon,
        PinLook::Color(color) => changed.color = color,
    }
    let notes = vec![changed];
    (notes[0] != *note).then_some(EditCommand::ReplaceNotes { layer, notes })
}

/// O canto de cima à esquerda do cartão de tamanho `card`, em pixels do
/// viewport: à direita do pino centrado em `pin`; sem caber, à esquerda dele;
/// sem caber para baixo, sobe. Nunca sai pelas bordas de cima e da esquerda.
pub(crate) fn card_corner(pin: (f32, f32), viewport: (f32, f32), card: (f32, f32)) -> (f32, f32) {
    let reach = PIN_HALF_PX + CARD_GAP_PX;
    let right = pin.0 + reach;
    let fits_right = right + card.0 + CARD_MARGIN_PX <= viewport.0;
    let x = if fits_right {
        right
    } else {
        pin.0 - reach - card.0
    };
    (
        inside(x, viewport.0, card.0),
        inside(pin.1 - PIN_HALF_PX, viewport.1, card.1),
    )
}

/// `start` empurrado para que `length` caiba em `0..side`; não cabendo, a margem.
fn inside(start: f32, side: f32, length: f32) -> f32 {
    let last = side - length - CARD_MARGIN_PX;
    start.min(last).max(CARD_MARGIN_PX)
}
