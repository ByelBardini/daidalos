//! A parede traçada ponto a ponto, sem UI: clicar no primeiro ponto (a até
//! 8 px de tela) fecha; duplo clique ou Enter termina aberta; o Backspace tira
//! o último ponto e o Esc desiste. A distância de tela vem de quem tem a
//! câmera.

use daidalos_core::geometry::WorldPoint;
use dioxus::prelude::Key;

use crate::editor::polygon_drawing::CLOSE_DISTANCE_PX;

/// Pontos mínimos de uma parede aberta.
const OPEN_MIN_POINTS: usize = 2;

/// Pontos mínimos de uma parede fechada.
const CLOSED_MIN_POINTS: usize = 3;

/// O que um gesto fez com o rascunho.
#[derive(Debug, Clone, PartialEq)]
pub enum WallStep {
    /// O rascunho segue.
    Continue,
    /// A parede fechada está pronta, com estes pontos.
    Close(Vec<WorldPoint>),
    /// A parede aberta está pronta, com estes pontos.
    Finish(Vec<WorldPoint>),
    /// Pontos de menos; o rascunho fica.
    Invalid,
}

/// Os pontos da parede em traço.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::wall_drawing::{WallDraft, WallStep};
/// use daidalos_core::geometry::WorldPoint;
///
/// let mut draft = WallDraft::default();
/// draft.click(WorldPoint::new(0.0, 0.0)?, f32::INFINITY);
/// draft.click(WorldPoint::new(3.0, 0.0)?, 210.0);
/// assert!(matches!(draft.finish(), WallStep::Finish(points) if points.len() == 2));
/// # Ok::<(), daidalos_core::geometry::WorldError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WallDraft {
    points: Vec<WorldPoint>,
}

impl WallDraft {
    /// Os pontos clicados, na ordem.
    #[must_use]
    pub fn points(&self) -> &[WorldPoint] {
        &self.points
    }

    /// Há parede em traço.
    #[must_use]
    pub fn is_drawing(&self) -> bool {
        !self.points.is_empty()
    }

    /// Um clique em `point`, a `screen_distance_to_first` pixels do primeiro.
    /// Ponto igual ao anterior é ignorado.
    pub fn click(&mut self, point: WorldPoint, screen_distance_to_first: f32) -> WallStep {
        if self.points.len() >= OPEN_MIN_POINTS && screen_distance_to_first <= CLOSE_DISTANCE_PX {
            return self.take(CLOSED_MIN_POINTS, WallStep::Close);
        }
        if self.points.last() != Some(&point) {
            self.points.push(point);
        }
        WallStep::Continue
    }

    /// Termina a parede aberta (duplo clique ou Enter).
    pub fn finish(&mut self) -> WallStep {
        self.take(OPEN_MIN_POINTS, WallStep::Finish)
    }

    /// Desiste do traço.
    pub fn escape(&mut self) {
        self.points.clear();
    }

    /// Enter, Backspace ou Esc com traço em curso; outra tecla → `None`.
    pub fn key(&mut self, key: &Key) -> Option<WallStep> {
        if !self.is_drawing() {
            return None;
        }
        match key {
            Key::Enter => Some(self.finish()),
            Key::Backspace => {
                self.points.pop();
                Some(WallStep::Continue)
            }
            Key::Escape => {
                self.escape();
                Some(WallStep::Continue)
            }
            _ => None,
        }
    }

    fn take(&mut self, minimum: usize, done: fn(Vec<WorldPoint>) -> WallStep) -> WallStep {
        if self.points.len() < minimum {
            return WallStep::Invalid;
        }
        done(std::mem::take(&mut self.points))
    }
}

#[cfg(test)]
mod tests;
