//! Os vértices da parede selecionada, sem UI: as alças, o arraste de um
//! ponto, a divisão de um segmento e a remoção. Quem valida é o core; a recusa
//! dele vira um [`VertexRefusal`] que a tela escreve no rodapé.

use daidalos_core::document::{Opening, OpeningKind, Wall, WallEditError, WallError, WallSegment};
use daidalos_core::geometry::{WorldError, WorldPoint, nearest_segment, snap_to_grid};

use crate::editor::camera::{Camera, ScreenPoint};
use crate::editor::wall_selection::{WALL_REACH_PX, WallSelection};

/// Por que a edição de um ponto foi recusada, com os valores do aviso.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::vertex_editing::VertexRefusal;
///
/// assert_ne!(VertexRefusal::Invalid, VertexRefusal::TooFewPoints { needed: 2 });
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VertexRefusal {
    /// A abertura deixaria de caber no segmento.
    DoesNotFit {
        /// Porta ou janela.
        kind: OpeningKind,
        /// A largura dela, em células.
        needed: f32,
        /// O que o segmento teria, em células.
        length: f32,
    },
    /// O ponto novo cairia no meio da abertura.
    CrossesOpening {
        /// Porta ou janela.
        kind: OpeningKind,
    },
    /// Remover o ponto levaria o segmento da abertura.
    HoldsOpening {
        /// Porta ou janela.
        kind: OpeningKind,
    },
    /// A parede ficaria com pontos de menos.
    TooFewPoints {
        /// O mínimo dela: 2 aberta, 3 fechada.
        needed: u32,
    },
    /// Outra recusa (pontos iguais, fora do mundo, aberturas sobrepostas).
    Invalid,
}

impl VertexRefusal {
    /// A recusa do core sobre `wall`.
    fn of(wall: &Wall, error: &WallEditError) -> Self {
        let kind_of = |found: &dyn Fn(&Opening) -> bool| {
            let opening = wall.openings().iter().find(|opening| found(opening));
            opening.map(|opening| opening.kind)
        };
        let known = match *error {
            WallEditError::Wall(WallError::OpeningDoesNotFit {
                segment,
                length,
                needed,
            }) => {
                let kind = kind_of(&|opening| {
                    opening.segment == segment && (opening.width.get() - needed).abs() < 1e-3
                });
                let kind = kind
                    .or_else(|| kind_of(&|opening| (opening.width.get() - needed).abs() < 1e-3));
                kind.map(|kind| Self::DoesNotFit {
                    kind,
                    needed,
                    length,
                })
            }
            WallEditError::OpeningCrossesNewPoint { opening, .. } => {
                kind_of(&|found| found.id == opening).map(|kind| Self::CrossesOpening { kind })
            }
            WallEditError::OpeningOnRemovedSegment { opening, .. } => {
                kind_of(&|found| found.id == opening).map(|kind| Self::HoldsOpening { kind })
            }
            WallEditError::Wall(WallError::TooFewPoints { .. }) => {
                Some(Self::TooFewPoints { needed: 2 })
            }
            WallEditError::Wall(WallError::ClosedTooFewPoints { .. }) => {
                Some(Self::TooFewPoints { needed: 3 })
            }
            _ => None,
        };
        known.unwrap_or(Self::Invalid)
    }
}

/// A parede que tem alças: a única selecionada, sem abertura junto.
#[must_use]
pub fn handled_wall<'a>(walls: &'a [Wall], selected: &WallSelection) -> Option<&'a Wall> {
    let [id] = selected.walls.as_slice() else {
        return None;
    };
    if !selected.openings.is_empty() {
        return None;
    }
    walls.iter().find(|wall| wall.id() == *id)
}

/// O meio de cada segmento.
#[must_use]
pub fn midpoints(wall: &Wall) -> Vec<WorldPoint> {
    wall.segments()
        .filter_map(|segment| along(segment, 0.5).ok())
        .collect()
}

fn along(segment: WallSegment, fraction: f32) -> Result<WorldPoint, WorldError> {
    let (start, end) = (segment.start, segment.end);
    let (dx, dy) = (end.x() - start.x(), end.y() - start.y());
    start.offset(dx * fraction, dy * fraction)
}

fn screen_distance(camera: Camera, at: ScreenPoint, point: WorldPoint) -> Option<f32> {
    let handle = camera.world_to_screen(point).ok()?;
    Some((handle.x() - at.x()).hypot(handle.y() - at.y()))
}

/// O vértice a até [`WALL_REACH_PX`] pixels de `at`; o mais próximo.
#[must_use]
pub fn vertex_under(wall: &Wall, camera: Camera, at: ScreenPoint) -> Option<usize> {
    let near = wall
        .points()
        .iter()
        .enumerate()
        .filter_map(|(index, point)| {
            let distance = screen_distance(camera, at, *point)?;
            (distance <= WALL_REACH_PX).then_some((index, distance))
        });
    near.min_by(|a, b| a.1.total_cmp(&b.1)).map(|found| found.0)
}

/// O arraste de um vértice: guarda a última parede válida.
#[derive(Debug, Clone, PartialEq)]
pub struct VertexDrag {
    original: Wall,
    index: usize,
    valid: Wall,
    refusal: Option<VertexRefusal>,
}

impl VertexDrag {
    /// Começa a arrastar o vértice `index` de `wall`.
    #[must_use]
    pub fn new(wall: Wall, index: usize) -> Self {
        Self {
            valid: wall.clone(),
            original: wall,
            index,
            refusal: None,
        }
    }

    /// O cursor foi a `point`: o vértice vai junto ou, se o core recusa, fica
    /// no último lugar válido.
    pub fn drag(&mut self, point: WorldPoint, snap: bool) {
        let target = if snap { snap_to_grid(point) } else { Ok(point) };
        let Ok(target) = target else {
            self.refusal = Some(VertexRefusal::Invalid);
            return;
        };
        match self.original.with_point_moved(self.index, target) {
            Ok(wall) => (self.valid, self.refusal) = (wall, None),
            Err(error) => self.refusal = Some(VertexRefusal::of(&self.original, &error)),
        }
    }

    /// A parede da prévia.
    #[must_use]
    pub const fn preview(&self) -> &Wall {
        &self.valid
    }

    /// Soltar: a parede nova (`None` se nada mudou) ou, além do limite, a
    /// recusa.
    ///
    /// # Errors
    ///
    /// [`VertexRefusal`] quando o botão sobe onde o core não aceita o ponto.
    pub fn release(self) -> Result<Option<Wall>, VertexRefusal> {
        if let Some(refusal) = self.refusal {
            return Err(refusal);
        }
        Ok((self.valid != self.original).then_some(self.valid))
    }
}

/// O duplo clique em `at`: divide o segmento sob o cursor (a até meia
/// espessura mais `margin` células); perto do meio, divide no meio. Fora da
/// parede, `None`.
#[must_use]
pub fn split_at(wall: &Wall, at: WorldPoint, margin: f32) -> Option<Result<Wall, VertexRefusal>> {
    let reach = wall.thickness().get() / 2.0 + margin;
    let hit = nearest_segment(std::slice::from_ref(wall), at, reach)?;
    let segment = wall.segments().nth(hit.segment)?;
    let from_middle = (hit.fraction.get() - 0.5).abs() * segment.length();
    let fraction = if from_middle <= margin {
        0.5
    } else {
        hit.fraction.get()
    };
    let point = along(segment, fraction).ok()?;
    let split = wall.with_point_inserted(hit.segment, point);
    Some(split.map_err(|error| VertexRefusal::of(wall, &error)))
}

/// A parede sem o vértice `index`.
///
/// # Errors
///
/// [`VertexRefusal`] quando sobrariam pontos de menos ou uma abertura sem
/// lugar.
pub fn without_vertex(wall: &Wall, index: usize) -> Result<Wall, VertexRefusal> {
    wall.with_point_removed(index)
        .map_err(|error| VertexRefusal::of(wall, &error))
}

#[cfg(test)]
mod tests;
