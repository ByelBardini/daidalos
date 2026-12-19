use thiserror::Error;

use super::ids::{OpeningId, WallId};
use super::opening::{Opening, OpeningKind, OpeningSprite, OpeningWidth, SegmentFraction};
use super::paint::Paint;
use super::wall::{Wall, WallError, WallSegment, WallThickness, opening_span};
use crate::geometry::{WorldError, WorldPoint, slot_along};

/// Tolerância de uma abertura encostada no ponto de divisão: a mesma folga do
/// encaixe da parede, para o arraste em `f32` não recusar por 1e-7.
const SPLIT_TOLERANCE: f32 = 1e-4;

/// Para onde vai uma abertura quando os segmentos mudam: o segmento novo e a
/// distância, em células, do início dele ao início do segmento antigo.
type Placement = (usize, f32);

/// Edição de parede recusada, citando o valor e a forma esperada. A parede
/// original nunca muda: toda edição devolve uma parede nova ou recusa.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{Color, Paint, Wall, WallId, WallThickness};
/// use daidalos_core::geometry::WorldPoint;
/// use uuid::Uuid;
///
/// let wall = Wall::new(
///     WallId::from_uuid(Uuid::from_u128(1)),
///     vec![WorldPoint::new(0.0, 0.0)?, WorldPoint::new(6.0, 0.0)?],
///     false,
///     WallThickness::DEFAULT,
///     Paint::Solid(Color::rgb(0x5b, 0x56, 0x4d)),
///     vec![],
/// )?;
/// let refused = wall.with_point_removed(0).unwrap_err();
/// assert_eq!(refused.to_string(), "wall must have >= 2 distinct points, got 1");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Error)]
pub enum WallEditError {
    /// A parede resultante não é válida (pontos, encaixe, sobreposição).
    #[error(transparent)]
    Wall(#[from] WallError),
    /// O ponto resultante saiu do alcance do mundo.
    #[error(transparent)]
    Point(#[from] WorldError),
    /// O vértice pedido não existe.
    #[error("point index must be < {count}, got {index}")]
    PointOutOfRange {
        /// O índice pedido.
        index: usize,
        /// Quantos pontos a parede tem.
        count: usize,
    },
    /// O segmento pedido não existe.
    #[error("segment index must be < {count}, got {segment}")]
    SegmentOutOfRange {
        /// O segmento pedido.
        segment: usize,
        /// Quantos segmentos a parede tem.
        count: usize,
    },
    /// Nenhuma abertura com esse id na parede.
    #[error("opening {opening} not found in wall {wall}")]
    OpeningNotFound {
        /// A abertura procurada.
        opening: OpeningId,
        /// A parede onde se procurou.
        wall: WallId,
    },
    /// O ponto novo cairia no meio de uma abertura.
    #[error("opening {opening} on segment {segment} crosses the new point")]
    OpeningCrossesNewPoint {
        /// O segmento dividido.
        segment: usize,
        /// A abertura cortada.
        opening: OpeningId,
    },
    /// O vértice removido leva embora o segmento de uma abertura.
    #[error("opening {opening} sits on segment {segment}, which the removal deletes")]
    OpeningOnRemovedSegment {
        /// O segmento que some.
        segment: usize,
        /// A abertura que estava nele.
        opening: OpeningId,
    },
}

/// Onde uma abertura arrastada cai: segmento, centro e largura, já encaixados.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{Color, OpeningSpan, Paint, Wall, WallId, WallThickness};
/// use daidalos_core::geometry::WorldPoint;
/// use uuid::Uuid;
///
/// let wall = Wall::new(
///     WallId::from_uuid(Uuid::from_u128(1)),
///     vec![WorldPoint::new(0.0, 0.0)?, WorldPoint::new(6.0, 0.0)?],
///     false,
///     WallThickness::DEFAULT,
///     Paint::Solid(Color::rgb(0x5b, 0x56, 0x4d)),
///     vec![],
/// )?;
/// let span = OpeningSpan::from_drag(&wall, 0, 2.0, 4.0, true);
/// assert_eq!(span.map(|span| span.width.get()), Some(2.0));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpeningSpan {
    /// O segmento da parede.
    pub segment: usize,
    /// O centro, como fração do segmento.
    pub center: SegmentFraction,
    /// A largura, em células.
    pub width: OpeningWidth,
}

impl OpeningSpan {
    /// O encaixe de um arraste de `start` a `end` (distâncias ao longo do
    /// segmento). `None` quando o segmento não existe ou é curto demais.
    #[must_use]
    #[expect(
        clippy::too_many_arguments,
        reason = "o plano fixa a assinatura (parede, segmento, início, fim, snap) que a fase 10 chama"
    )]
    pub fn from_drag(
        wall: &Wall,
        segment: usize,
        start: f32,
        end: f32,
        snap: bool,
    ) -> Option<Self> {
        let geometry = wall.segments().nth(segment)?;
        let slot = slot_along(geometry, start, end, snap)?;
        Some(Self {
            segment,
            center: slot.center,
            width: slot.width,
        })
    }

    /// A abertura desse encaixe, fechada, sem espelho e com o desenho padrão
    /// do tipo.
    #[must_use]
    pub const fn into_opening(self, id: OpeningId, kind: OpeningKind) -> Opening {
        Opening {
            id,
            kind,
            segment: self.segment,
            center: self.center,
            width: self.width,
            sprite: OpeningSprite::default_for(kind),
            open: false,
            flip_x: false,
            flip_y: false,
        }
    }
}

impl Wall {
    /// A parede deslocada em `(dx, dy)`; as aberturas acompanham.
    ///
    /// # Errors
    ///
    /// [`WallEditError::Point`] quando um ponto sairia do mundo.
    pub fn translated(&self, dx: f32, dy: f32) -> Result<Self, WallEditError> {
        let points = (self.points().iter())
            .map(|point| point.offset(dx, dy))
            .collect::<Result<Vec<_>, _>>()?;
        self.rebuilt(points, self.openings().to_vec())
    }

    /// A parede com o vértice `index` em `point`; as aberturas ficam na mesma
    /// fração do segmento.
    ///
    /// # Errors
    ///
    /// [`WallEditError::PointOutOfRange`], ou o [`WallError`] de uma abertura
    /// que deixaria de caber.
    pub fn with_point_moved(&self, index: usize, point: WorldPoint) -> Result<Self, WallEditError> {
        let mut points = self.points().to_vec();
        *point_slot(&mut points, index)? = point;
        self.rebuilt(points, self.openings().to_vec())
    }

    /// A parede com `point` dividindo o `segment`: as aberturas de cada lado
    /// vão para o segmento certo, com o centro recalculado.
    ///
    /// # Errors
    ///
    /// [`WallEditError::SegmentOutOfRange`]; [`WallEditError::OpeningCrossesNewPoint`]
    /// para a abertura que o ponto cortaria.
    pub fn with_point_inserted(
        &self,
        segment: usize,
        point: WorldPoint,
    ) -> Result<Self, WallEditError> {
        let count = self.segment_count();
        let geometry = self
            .segments()
            .nth(segment)
            .ok_or(WallEditError::SegmentOutOfRange { segment, count })?;
        let (length, split) = (geometry.length(), along(geometry, point));
        let mut points = self.points().to_vec();
        points.insert(segment + 1, point);
        self.relocated(points, |opening| {
            split_placement(opening, segment, length, split)
        })
    }

    /// A parede sem o vértice `index`: os dois segmentos vizinhos viram um e as
    /// aberturas são reindexadas.
    ///
    /// # Errors
    ///
    /// [`WallEditError::PointOutOfRange`]; o [`WallError`] da parede que sobra
    /// (pontos de menos); [`WallEditError::OpeningOnRemovedSegment`] ou a que
    /// deixaria de caber.
    pub fn with_point_removed(&self, index: usize) -> Result<Self, WallEditError> {
        let mut points = self.points().to_vec();
        point_slot(&mut points, index)?;
        points.remove(index);
        let closed = self.is_closed();
        let lengths: Vec<f32> = self.segments().map(|segment| segment.length()).collect();
        self.relocated(points, |opening| {
            Ok(merged_placement(opening.segment, index, closed, &lengths))
        })
    }

    /// A parede com a abertura a mais.
    ///
    /// # Errors
    ///
    /// O [`WallError`] de uma abertura que não cabe, sobrepõe ou repete id.
    pub fn with_opening_added(&self, opening: Opening) -> Result<Self, WallEditError> {
        let mut openings = self.openings().to_vec();
        openings.push(opening);
        self.rebuilt(self.points().to_vec(), openings)
    }

    /// A parede com a abertura `id` trocada por `opening` (mover, redimensionar
    /// ou trocar porta por janela).
    ///
    /// # Errors
    ///
    /// [`WallEditError::OpeningNotFound`] ou o [`WallError`] da troca.
    pub fn with_opening_replaced(
        &self,
        id: OpeningId,
        opening: Opening,
    ) -> Result<Self, WallEditError> {
        let mut openings = self.openings().to_vec();
        *opening_slot(self.id(), &mut openings, id)? = opening;
        self.rebuilt(self.points().to_vec(), openings)
    }

    /// A parede sem a abertura `id`.
    ///
    /// # Errors
    ///
    /// [`WallEditError::OpeningNotFound`].
    pub fn with_opening_removed(&self, id: OpeningId) -> Result<Self, WallEditError> {
        let mut openings = self.openings().to_vec();
        opening_slot(self.id(), &mut openings, id)?;
        openings.retain(|opening| opening.id != id);
        self.rebuilt(self.points().to_vec(), openings)
    }

    /// A parede com outra espessura e pintura.
    ///
    /// # Errors
    ///
    /// Nunca recusa hoje; devolve `Result` para seguir o mesmo caminho das
    /// outras edições (o construtor é a única fonte de validação).
    pub fn with_style(
        &self,
        thickness: WallThickness,
        paint: Paint,
    ) -> Result<Self, WallEditError> {
        let styled = Self::new(
            self.id(),
            self.points().to_vec(),
            self.is_closed(),
            thickness,
            paint,
            self.openings().to_vec(),
        )?;
        Ok(styled.with_group(self.group()))
    }

    fn rebuilt(
        &self,
        points: Vec<WorldPoint>,
        openings: Vec<Opening>,
    ) -> Result<Self, WallEditError> {
        let rebuilt = Self::new(
            self.id(),
            points,
            self.is_closed(),
            self.thickness(),
            self.paint().clone(),
            openings,
        )?;
        Ok(rebuilt.with_group(self.group()))
    }

    /// Valida o formato dos pontos novos e leva cada abertura para onde
    /// `place` manda, recalculando o centro pelo comprimento do segmento novo.
    fn relocated(
        &self,
        points: Vec<WorldPoint>,
        place: impl Fn(&Opening) -> Result<Option<Placement>, WallEditError>,
    ) -> Result<Self, WallEditError> {
        let shape = self.rebuilt(points.clone(), vec![])?;
        let old: Vec<f32> = self.segments().map(|segment| segment.length()).collect();
        let new: Vec<f32> = shape.segments().map(|segment| segment.length()).collect();
        let mut moved = Vec::new();
        for opening in self.openings() {
            let Some((segment, offset)) = place(opening)? else {
                let id = opening.id;
                return Err(WallEditError::OpeningOnRemovedSegment {
                    segment: opening.segment,
                    opening: id,
                });
            };
            let length = new.get(segment).copied().unwrap_or_default();
            let at = offset + opening.center.get() * old[opening.segment];
            moved.push(replaced_at(opening, segment, at, length)?);
        }
        shape.rebuilt(points, moved)
    }
}

fn point_slot(points: &mut [WorldPoint], index: usize) -> Result<&mut WorldPoint, WallEditError> {
    let count = points.len();
    points
        .get_mut(index)
        .ok_or(WallEditError::PointOutOfRange { index, count })
}

fn opening_slot(
    wall: WallId,
    openings: &mut [Opening],
    id: OpeningId,
) -> Result<&mut Opening, WallEditError> {
    (openings.iter_mut().find(|opening| opening.id == id))
        .ok_or(WallEditError::OpeningNotFound { opening: id, wall })
}

/// A distância, ao longo do segmento, da projeção de `point` (limitada às pontas).
fn along(segment: WallSegment, point: WorldPoint) -> f32 {
    let (dx, dy) = (
        segment.end.x() - segment.start.x(),
        segment.end.y() - segment.start.y(),
    );
    let (px, py) = (point.x() - segment.start.x(), point.y() - segment.start.y());
    let length = segment.length();
    ((px * dx + py * dy) / length).clamp(0.0, length)
}

/// Divisão de um segmento no ponto `split`: a abertura inteira de cada lado vai
/// para o segmento certo; a que o ponto cortaria é recusada.
fn split_placement(
    opening: &Opening,
    segment: usize,
    length: f32,
    split: f32,
) -> Result<Option<Placement>, WallEditError> {
    if opening.segment != segment {
        return Ok(Some((shifted(opening.segment, segment), 0.0)));
    }
    let (start, end) = opening_span(opening, length);
    if end <= split + SPLIT_TOLERANCE {
        return Ok(Some((segment, 0.0)));
    }
    if start >= split - SPLIT_TOLERANCE {
        return Ok(Some((segment + 1, -split)));
    }
    Err(WallEditError::OpeningCrossesNewPoint {
        segment,
        opening: opening.id,
    })
}

const fn shifted(old: usize, split_segment: usize) -> usize {
    if old > split_segment { old + 1 } else { old }
}

/// Remoção do vértice `index`: o segmento que chega e o que sai viram um (o
/// segundo começa depois do primeiro). Numa aberta, tirar a ponta apaga o
/// segmento dela (`None`).
fn merged_placement(old: usize, index: usize, closed: bool, lengths: &[f32]) -> Option<Placement> {
    let last = lengths.len() - 1;
    if index == 0 && closed {
        return Some(match old {
            other if other == last => (last - 1, 0.0),
            0 => (last - 1, lengths[last]),
            other => (other - 1, 0.0),
        });
    }
    if index == 0 {
        return old.checked_sub(1).map(|segment| (segment, 0.0));
    }
    if !closed && index > last {
        return (old != last).then_some((old, 0.0));
    }
    let incoming = index - 1;
    Some(match old {
        seg if seg <= incoming => (seg, 0.0),
        seg if seg == index => (incoming, lengths[incoming]),
        seg => (seg - 1, 0.0),
    })
}

/// A abertura levada ao `segment` novo, `at` células depois do início dele.
fn replaced_at(
    opening: &Opening,
    segment: usize,
    at: f32,
    length: f32,
) -> Result<Opening, WallEditError> {
    let does_not_fit = WallError::OpeningDoesNotFit {
        segment,
        length,
        needed: opening.width.get(),
    };
    let center = SegmentFraction::new(at / length).map_err(|_| does_not_fit)?;
    Ok(Opening {
        segment,
        center,
        ..opening.clone()
    })
}

#[cfg(test)]
mod tests;
