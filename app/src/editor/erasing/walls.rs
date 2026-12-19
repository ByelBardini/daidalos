//! A Borracha numa camada de Paredes. "Por onde passa" corta o trecho tocado;
//! "Item inteiro" tira a parede. Porta ou janela tocada sai sozinha e o vão
//! dela não é cortado no mesmo arraste.
//!
//! `walls` são as paredes como no começo do arraste, de baixo para cima.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{LayerId, Opening, OpeningId, Wall, WallId};
use daidalos_core::geometry::WorldPoint;

use super::{cells_across, one_step, samples, step_for};
use crate::editor::brush_stroke::StrokeTrail;
use crate::editor::camera::Camera;
use crate::editor::paint_settings::{EraserMode, PaintSettings};
use crate::editor::wall_selection::{WALL_REACH_PX, WallPick, pick_at};

#[cfg(test)]
mod tests;

#[derive(Debug, Clone)]
pub(super) struct WallEraser {
    walls: Vec<Wall>,
    stroke: WallStroke,
}

#[derive(Debug, Clone)]
enum WallStroke {
    Piece(StrokeTrail),
    Item {
        last: WorldPoint,
        picked: Vec<WallPick>,
    },
}

/// O que muda na camada, parede a parede.
#[derive(Default)]
struct WallChanges {
    replaced: Vec<Wall>,
    /// `(índice na camada já com os pedaços anteriores, pedaço)`.
    added: Vec<(usize, Wall)>,
    removed: Vec<WallId>,
}

impl WallEraser {
    pub(super) fn start(
        settings: &PaintSettings,
        camera: Camera,
        at: WorldPoint,
        walls: &[Wall],
    ) -> Self {
        let stroke = match settings.eraser_mode {
            EraserMode::Piece => {
                let (width, softness) = (settings.eraser_width, settings.eraser_softness);
                WallStroke::Piece(StrokeTrail::start(at, width, softness))
            }
            EraserMode::Item => WallStroke::Item {
                last: at,
                picked: Vec::new(),
            },
        };
        let mut eraser = Self {
            walls: walls.to_vec(),
            stroke,
        };
        eraser.pick(camera, at);
        eraser
    }

    pub(super) fn extend(&mut self, camera: Camera, at: WorldPoint) {
        match &mut self.stroke {
            WallStroke::Piece(trail) => trail.extend(at),
            WallStroke::Item { last, .. } => {
                let from = std::mem::replace(last, at);
                for sample in samples(from, at, step_for(camera, at, WALL_REACH_PX)) {
                    self.pick(camera, sample);
                }
            }
        }
    }

    /// No "Item inteiro", marca a parede ou abertura de cima sob `at`.
    fn pick(&mut self, camera: Camera, at: WorldPoint) {
        let WallStroke::Item { picked, .. } = &mut self.stroke else {
            return;
        };
        let Some(margin) = cells_across(camera, at, WALL_REACH_PX) else {
            return;
        };
        if let Some(found) = pick_at(&self.walls, at, margin)
            && !picked.contains(&found)
        {
            picked.push(found);
        }
    }

    pub(super) fn command(
        &self,
        layer: LayerId,
        mut new_id: impl FnMut() -> WallId,
    ) -> Option<EditCommand> {
        let mut changes = WallChanges::default();
        let mut index = 0;
        for wall in &self.walls {
            let added = self
                .pieces(wall, &mut new_id)
                .map_or(0, |pieces| changes.take(wall.id(), index, pieces));
            index += 1 + added;
        }
        changes.command(layer)
    }

    /// No que `wall` vira: `None` sem mudança, vazio quando some.
    fn pieces(&self, wall: &Wall, new_id: &mut impl FnMut() -> WallId) -> Option<Vec<Wall>> {
        match &self.stroke {
            WallStroke::Piece(trail) => cut_pieces(wall, trail, new_id),
            WallStroke::Item { picked, .. } => picked_pieces(wall, picked),
        }
    }
}

fn cut_pieces(
    wall: &Wall,
    trail: &StrokeTrail,
    new_id: &mut impl FnMut() -> WallId,
) -> Option<Vec<Wall>> {
    let path = trail.path();
    let under = wall.openings_under(path.points(), path.width());
    let (stripped, taken) = without_openings(wall, &under);
    stripped
        .cut(path.points(), path.width(), &taken, new_id)
        .or_else(|| (!taken.is_empty()).then(|| vec![stripped]))
}

fn picked_pieces(wall: &Wall, picked: &[WallPick]) -> Option<Vec<Wall>> {
    if picked.contains(&WallPick::Wall(wall.id())) {
        return Some(Vec::new());
    }
    let chosen: Vec<OpeningId> = picked
        .iter()
        .filter_map(|pick| match pick {
            WallPick::Opening(id) => Some(*id),
            WallPick::Wall(_) => None,
        })
        .collect();
    let (stripped, taken) = without_openings(wall, &chosen);
    (!taken.is_empty()).then(|| vec![stripped])
}

/// A parede sem as aberturas de `ids` que são dela, e as que saíram.
fn without_openings(wall: &Wall, ids: &[OpeningId]) -> (Wall, Vec<Opening>) {
    let mut stripped = wall.clone();
    let mut taken = Vec::new();
    for &id in ids {
        let found = stripped.openings().iter().find(|opening| opening.id == id);
        let Some(found) = found.cloned() else {
            continue;
        };
        match stripped.with_opening_removed(id) {
            Ok(next) => {
                stripped = next;
                taken.push(found);
            }
            Err(error) => tracing::warn!(%error, "opening kept by the eraser"),
        }
    }
    (stripped, taken)
}

impl WallChanges {
    /// Anota os pedaços da parede `id`, que está em `index`; devolve quantas
    /// paredes novas entraram logo acima dela.
    fn take(&mut self, id: WallId, index: usize, pieces: Vec<Wall>) -> usize {
        let mut pieces = pieces.into_iter();
        let Some(first) = pieces.next() else {
            self.removed.push(id);
            return 0;
        };
        self.replaced.push(first);
        let before = self.added.len();
        self.added.extend((index + 1..).zip(pieces));
        self.added.len() - before
    }

    /// Troca, insere e só então tira: os índices contam as que ainda vão sair.
    fn command(self, layer: LayerId) -> Option<EditCommand> {
        let replace = (!self.replaced.is_empty()).then_some(EditCommand::ReplaceWalls {
            layer,
            walls: self.replaced,
        });
        let insert = (!self.added.is_empty()).then_some(EditCommand::RestoreWalls {
            layer,
            walls: self.added,
        });
        let remove = (!self.removed.is_empty()).then_some(EditCommand::RemoveWalls {
            layer,
            ids: self.removed,
        });
        one_step([replace, insert, remove])
    }
}
