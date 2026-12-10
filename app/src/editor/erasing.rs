//! O arraste da Borracha, sem UI. "Por onde passa" junta o caminho e recorta,
//! no fim, o que ele toca; "Item inteiro" marca, a cada ponto, o item de cima
//! sob o cursor. Os dois dão um passo de undo.
//!
//! `shapes` são os itens da camada ativa, de baixo para cima, como estavam
//! quando o arraste começou: o documento não muda no meio dele.

use std::collections::HashSet;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{AreaFill, CellSet, FloorGeometry, LayerId, ShapeId};
use daidalos_core::geometry::{CellCoord, WorldPoint};

use crate::editor::brush_stroke::StrokeTrail;
use crate::editor::paint_settings::{EraserMode, PaintSettings};

/// Passo entre dois eventos no "Item inteiro", em células: metade do traço mais
/// fino, para o arraste rápido não saltar nenhum.
const SAMPLE_STEP: f32 = 0.125;
/// Teto de amostras entre dois eventos (512 células).
const MAX_SAMPLES: usize = 4096;

/// O que o arraste tira da camada: os itens que mudam (no lugar de antes) e os
/// que somem. É a prévia e também o que o comando grava.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::erasing::Erasure;
///
/// assert!(Erasure::default().is_empty());
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Erasure {
    /// Itens que ficam, já recortados ou sem as células apagadas.
    pub replaced: Vec<AreaFill>,
    /// Itens que saem inteiros.
    pub removed: Vec<ShapeId>,
}

impl Erasure {
    /// Se nada é tirado.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.replaced.is_empty() && self.removed.is_empty()
    }

    /// O comando de um passo de undo; sem nada tirado, nenhum.
    fn command(self, layer: LayerId) -> Option<EditCommand> {
        let replace = (!self.replaced.is_empty()).then_some(EditCommand::ReplaceShapes {
            layer,
            shapes: self.replaced,
        });
        let remove = (!self.removed.is_empty()).then_some(EditCommand::RemoveShapes {
            layer,
            ids: self.removed,
        });
        match (replace, remove) {
            (Some(replace), Some(remove)) => Some(EditCommand::Batch(vec![replace, remove])),
            (replace, remove) => replace.or(remove),
        }
    }
}

/// Um arraste de borracha em andamento, no modo que a barra marcava ao começar.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::erasing::EraserStroke;
/// use daidalos_app::editor::paint_settings::PaintSettings;
/// use daidalos_core::document::LayerId;
/// use daidalos_core::geometry::WorldPoint;
///
/// let at = WorldPoint::new(1.0, 1.0)?;
/// let stroke = EraserStroke::start(&PaintSettings::default(), at, &[]);
/// assert_eq!(stroke.finish(LayerId::FIRST, &[]), None);
/// # Ok::<(), daidalos_core::geometry::WorldError>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct EraserStroke(Eraser);

#[derive(Debug, Clone, PartialEq)]
enum Eraser {
    Piece(StrokeTrail),
    Item { last: WorldPoint, marks: Marks },
}

/// O que o "Item inteiro" já marcou: itens inteiros e, nos de célula, células.
#[derive(Debug, Clone, Default, PartialEq)]
struct Marks {
    items: HashSet<ShapeId>,
    cells: HashSet<(ShapeId, CellCoord)>,
}

impl EraserStroke {
    /// O botão desceu em `at`.
    #[must_use]
    pub fn start(settings: &PaintSettings, at: WorldPoint, shapes: &[AreaFill]) -> Self {
        Self(match settings.eraser_mode {
            EraserMode::Piece => {
                let (width, softness) = (settings.eraser_width, settings.eraser_softness);
                Eraser::Piece(StrokeTrail::start(at, width, softness))
            }
            EraserMode::Item => {
                let mut marks = Marks::default();
                marks.mark(at, shapes);
                Eraser::Item { last: at, marks }
            }
        })
    }

    /// O cursor foi a `at`.
    pub fn extend(&mut self, at: WorldPoint, shapes: &[AreaFill]) {
        match &mut self.0 {
            Eraser::Piece(trail) => trail.extend(at),
            Eraser::Item { last, marks } => {
                for sample in samples(*last, at) {
                    marks.mark(sample, shapes);
                }
                *last = at;
            }
        }
    }

    /// O que sairia se o botão subisse agora.
    #[must_use]
    pub fn preview(&self, shapes: &[AreaFill]) -> Erasure {
        match &self.0 {
            Eraser::Piece(trail) => cut(trail, shapes),
            Eraser::Item { marks, .. } => marks.erasure(shapes),
        }
    }

    /// O botão subiu: o comando, ou `None` quando nada foi atingido.
    #[must_use]
    pub fn finish(self, layer: LayerId, shapes: &[AreaFill]) -> Option<EditCommand> {
        self.preview(shapes).command(layer)
    }
}

/// "Por onde passa": só os itens tocados ganham o recorte.
fn cut(trail: &StrokeTrail, shapes: &[AreaFill]) -> Erasure {
    let path = trail.path();
    let replaced = shapes
        .iter()
        .filter(|item| item.touched_by(&path))
        .map(|item| item.erased(path.clone()))
        .collect();
    Erasure {
        replaced,
        removed: Vec::new(),
    }
}

/// Os pontos de `from` (de fora) até `to` (incluído), a até [`SAMPLE_STEP`].
fn samples(from: WorldPoint, to: WorldPoint) -> impl Iterator<Item = WorldPoint> {
    let (dx, dy) = (to.x() - from.x(), to.y() - from.y());
    let pieces = (dx.hypot(dy) / SAMPLE_STEP).ceil();
    std::iter::successors(Some(1.0_f32), |index| Some(index + 1.0))
        .take_while(move |&index| index < pieces)
        .take(MAX_SAMPLES)
        .filter_map(move |index| {
            let along = index / pieces;
            from.offset(dx * along, dy * along).ok()
        })
        .chain([to])
}

impl Marks {
    /// Marca o item de cima que pinta `at`. Já marcado, nada muda: o que está
    /// embaixo dele fica.
    fn mark(&mut self, at: WorldPoint, shapes: &[AreaFill]) {
        let top = shapes
            .iter()
            .rev()
            .find(|item| item.bounds().contains(at) && item.paints(at));
        let Some(item) = top else { return };
        let FloorGeometry::Cells(set) = item.geometry() else {
            self.items.insert(item.id());
            return;
        };
        if let Some(cell) = cell_under(set, at) {
            self.cells.insert((item.id(), cell));
        }
    }

    fn erasure(&self, shapes: &[AreaFill]) -> Erasure {
        let mut erasure = Erasure::default();
        for item in shapes {
            if self.items.contains(&item.id()) {
                erasure.removed.push(item.id());
                continue;
            }
            let FloorGeometry::Cells(set) = item.geometry() else {
                continue;
            };
            let left: Vec<CellCoord> = set
                .cells()
                .iter()
                .copied()
                .filter(|&cell| !self.cells.contains(&(item.id(), cell)))
                .collect();
            if left.len() == set.cells().len() {
                continue;
            }
            match CellSet::new(left) {
                Ok(left) => erasure
                    .replaced
                    .push(item.with_geometry(FloorGeometry::Cells(left))),
                // Só falha vazio: as que sobram continuam sem repetir.
                Err(_) => erasure.removed.push(item.id()),
            }
        }
        erasure
    }
}

/// A célula do item sob o ponto. Na borda entre duas, a do arredondamento para
/// baixo pode não ser do item: vale a que o item tem e encosta no ponto.
fn cell_under(set: &CellSet, at: WorldPoint) -> Option<CellCoord> {
    let cells = set.cells();
    CellCoord::containing(at)
        .ok()
        .filter(|cell| cells.contains(cell))
        .or_else(|| {
            cells
                .iter()
                .copied()
                .find(|cell| cell.bounds().contains(at))
        })
}

#[cfg(test)]
mod tests;
