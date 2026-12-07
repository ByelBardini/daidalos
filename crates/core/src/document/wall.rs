use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::ids::{OpeningId, WallId};
use super::opening::Opening;
use super::paint::Paint;
use crate::geometry::WorldPoint;

/// Tolerância das contas de encaixe: a fração vem de arrastes em `f32`, e uma
/// abertura que encosta na ponta do segmento não pode ser recusada por 1e-7.
const FIT_TOLERANCE: f32 = 1e-4;

/// Espessura da parede em células, garantida em `(0.0, 1.0]`.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::WallThickness;
///
/// assert_eq!(WallThickness::new(0.35)?.get(), 0.35);
/// assert!(WallThickness::new(0.0).is_err());
/// # Ok::<(), daidalos_core::document::WallThicknessError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "f32", into = "f32")]
pub struct WallThickness(f32);

/// Espessura da parede fora da faixa, citando o valor.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{WallThickness, WallThicknessError};
///
/// assert_eq!(WallThickness::new(1.5), Err(WallThicknessError::OutOfRange { value: 1.5 }));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Error)]
pub enum WallThicknessError {
    /// Fora de `(0.0, 1.0]` célula, ou `NaN`.
    #[error("wall thickness must be (0.0, 1.0] cells, got {value}")]
    OutOfRange {
        /// O valor recusado.
        value: f32,
    },
}

impl WallThickness {
    /// A espessura de uma parede nova: 0,2 célula.
    pub const DEFAULT: Self = Self(0.2);

    /// Aceita `(0.0, 1.0]` célula.
    ///
    /// # Errors
    ///
    /// [`WallThicknessError::OutOfRange`] para `<= 0`, `> 1` ou `NaN`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::WallThickness;
    ///
    /// assert!(WallThickness::new(1.0).is_ok());
    /// assert!(WallThickness::new(1.01).is_err());
    /// ```
    pub fn new(value: f32) -> Result<Self, WallThicknessError> {
        if value.is_nan() || value <= 0.0 || value > 1.0 {
            return Err(WallThicknessError::OutOfRange { value });
        }
        Ok(Self(value))
    }

    /// A espessura em células.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::WallThickness;
    ///
    /// assert_eq!(WallThickness::DEFAULT.get(), 0.2);
    /// ```
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }
}

impl Default for WallThickness {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl TryFrom<f32> for WallThickness {
    type Error = WallThicknessError;

    fn try_from(value: f32) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<WallThickness> for f32 {
    fn from(thickness: WallThickness) -> Self {
        thickness.get()
    }
}

/// Um segmento da parede: do ponto `start` ao ponto `end`.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::WallSegment;
/// use daidalos_core::geometry::WorldPoint;
///
/// let segment = WallSegment { start: WorldPoint::new(0.0, 0.0)?, end: WorldPoint::new(3.0, 4.0)? };
/// assert_eq!(segment.length(), 5.0);
/// # Ok::<(), daidalos_core::geometry::WorldError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallSegment {
    /// Onde o segmento começa.
    pub start: WorldPoint,
    /// Onde o segmento termina.
    pub end: WorldPoint,
}

impl WallSegment {
    /// O comprimento, em células.
    #[must_use]
    pub fn length(&self) -> f32 {
        (self.end.x() - self.start.x()).hypot(self.end.y() - self.start.y())
    }
}

/// Parede recusada, citando o valor e a forma esperada.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{Color, Paint, Wall, WallId, WallThickness};
/// use uuid::Uuid;
///
/// let refused = Wall::new(
///     WallId::from_uuid(Uuid::from_u128(1)),
///     vec![],
///     false,
///     WallThickness::DEFAULT,
///     Paint::Solid(Color::rgb(0x5b, 0x56, 0x4d)),
///     vec![],
/// )
/// .unwrap_err();
/// assert_eq!(refused.to_string(), "wall must have >= 2 distinct points, got 0");
/// ```
#[derive(Debug, Clone, PartialEq, Error)]
pub enum WallError {
    /// Parede aberta com menos de 2 pontos.
    #[error("wall must have >= 2 distinct points, got {count}")]
    TooFewPoints {
        /// Quantos pontos vieram.
        count: usize,
    },
    /// Parede fechada com menos de 3 pontos.
    #[error("closed wall must have >= 3 distinct points, got {count}")]
    ClosedTooFewPoints {
        /// Quantos pontos vieram.
        count: usize,
    },
    /// Dois pontos iguais em sequência.
    #[error("wall segment {segment} has length 0: its two points are equal")]
    ZeroLengthSegment {
        /// Índice do segmento sem comprimento.
        segment: usize,
    },
    /// A abertura aponta um segmento que a parede não tem.
    #[error("opening segment must be < {count}, got {segment}")]
    SegmentOutOfRange {
        /// O segmento pedido.
        segment: usize,
        /// Quantos segmentos a parede tem.
        count: usize,
    },
    /// A abertura passa das pontas do segmento.
    #[error(
        "opening does not fit: segment {segment} is {length} cells long, opening needs {needed}"
    )]
    OpeningDoesNotFit {
        /// O segmento.
        segment: usize,
        /// Comprimento do segmento, em células.
        length: f32,
        /// A largura da abertura, em células.
        needed: f32,
    },
    /// Duas aberturas ocupam o mesmo trecho do segmento.
    #[error("openings {first} and {second} overlap on segment {segment}")]
    OverlappingOpenings {
        /// O segmento.
        segment: usize,
        /// A primeira abertura.
        first: OpeningId,
        /// A segunda abertura.
        second: OpeningId,
    },
    /// Dois ids de abertura iguais na mesma parede.
    #[error("wall has duplicate opening id {id}")]
    DuplicateOpeningId {
        /// O id repetido.
        id: OpeningId,
    },
}

/// Uma parede: polilinha com espessura e pintura, aberta ou fechada, que
/// guarda as portas e janelas presas aos seus segmentos. Campos privados: só
/// o construtor, que recusa o inválido, cria uma. Para mudar, constrói-se
/// outra com o mesmo id.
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
/// assert_eq!(wall.segment_count(), 1);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawWall")]
pub struct Wall {
    id: WallId,
    points: Vec<WorldPoint>,
    closed: bool,
    thickness: WallThickness,
    paint: Paint,
    openings: Vec<Opening>,
}

/// A parede como gravada; ler passa pelo construtor.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawWall {
    id: WallId,
    points: Vec<WorldPoint>,
    closed: bool,
    thickness: WallThickness,
    paint: Paint,
    openings: Vec<Opening>,
}

impl TryFrom<RawWall> for Wall {
    type Error = WallError;

    fn try_from(raw: RawWall) -> Result<Self, Self::Error> {
        Self::new(
            raw.id,
            raw.points,
            raw.closed,
            raw.thickness,
            raw.paint,
            raw.openings,
        )
    }
}

impl Wall {
    /// Cria a parede conferindo pontos, segmentos e aberturas.
    ///
    /// # Errors
    ///
    /// [`WallError`] para menos pontos que o mínimo (2 aberta, 3 fechada),
    /// segmento de comprimento 0, abertura num segmento que não existe, que
    /// não cabe, que se sobrepõe a outra ou com id repetido.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{Color, Paint, Wall, WallId, WallThickness};
    /// use daidalos_core::geometry::WorldPoint;
    /// use uuid::Uuid;
    ///
    /// let square = [(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)]
    ///     .map(|(x, y)| WorldPoint::new(x, y))
    ///     .into_iter()
    ///     .collect::<Result<Vec<_>, _>>()?;
    /// let wall = Wall::new(
    ///     WallId::from_uuid(Uuid::from_u128(1)),
    ///     square,
    ///     true,
    ///     WallThickness::DEFAULT,
    ///     Paint::Solid(Color::rgb(0x5b, 0x56, 0x4d)),
    ///     vec![],
    /// )?;
    /// assert_eq!(wall.segment_count(), 4);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[expect(
        clippy::too_many_arguments,
        reason = "o plano fixa a assinatura de 6 campos que as fases 2 a 13 chamam"
    )]
    pub fn new(
        id: WallId,
        points: Vec<WorldPoint>,
        closed: bool,
        thickness: WallThickness,
        paint: Paint,
        openings: Vec<Opening>,
    ) -> Result<Self, WallError> {
        check_points(&points, closed)?;
        check_openings(&points, closed, &openings)?;
        Ok(Self {
            id,
            points,
            closed,
            thickness,
            paint,
            openings,
        })
    }

    /// O id.
    #[must_use]
    pub const fn id(&self) -> WallId {
        self.id
    }

    /// Os vértices, na ordem em que foram desenhados.
    #[must_use]
    pub fn points(&self) -> &[WorldPoint] {
        &self.points
    }

    /// Se o último ponto liga de volta ao primeiro.
    #[must_use]
    pub const fn is_closed(&self) -> bool {
        self.closed
    }

    /// A espessura.
    #[must_use]
    pub const fn thickness(&self) -> WallThickness {
        self.thickness
    }

    /// A pintura: cor ou textura.
    #[must_use]
    pub const fn paint(&self) -> &Paint {
        &self.paint
    }

    /// As portas e janelas presas à parede.
    #[must_use]
    pub fn openings(&self) -> &[Opening] {
        &self.openings
    }

    /// Quantos segmentos a parede tem: um a menos que os pontos quando
    /// aberta, igual a eles quando fechada.
    #[must_use]
    pub fn segment_count(&self) -> usize {
        segment_count(self.points.len(), self.closed)
    }

    /// Os segmentos em ordem; o índice é o `segment` das aberturas.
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
    /// assert_eq!(wall.segments().next().map(|s| s.length()), Some(6.0));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn segments(&self) -> impl Iterator<Item = WallSegment> + '_ {
        segments_of(&self.points, self.closed)
    }
}

/// O trecho do segmento que a abertura ocupa, em células a partir do início:
/// `(centro − largura/2, centro + largura/2)`. A única conta de encaixe: serve
/// ao "cabe" e ao "sobrepõe" daqui e, depois, a quem recorta a parede.
pub(crate) fn opening_span(opening: &Opening, segment_length: f32) -> (f32, f32) {
    let center = opening.center.get() * segment_length;
    let half = opening.width.get() / 2.0;
    (center - half, center + half)
}

fn segment_count(points: usize, closed: bool) -> usize {
    if closed {
        points
    } else {
        points.saturating_sub(1)
    }
}

fn segments_of(points: &[WorldPoint], closed: bool) -> impl Iterator<Item = WallSegment> + '_ {
    let ends = points.iter().copied().cycle().skip(1);
    points
        .iter()
        .copied()
        .zip(ends)
        .take(segment_count(points.len(), closed))
        .map(|(start, end)| WallSegment { start, end })
}

fn check_points(points: &[WorldPoint], closed: bool) -> Result<(), WallError> {
    let count = points.len();
    if closed && count < 3 {
        return Err(WallError::ClosedTooFewPoints { count });
    }
    if count < 2 {
        return Err(WallError::TooFewPoints { count });
    }
    match segments_of(points, closed).position(|segment| segment.length() <= 0.0) {
        Some(segment) => Err(WallError::ZeroLengthSegment { segment }),
        None => Ok(()),
    }
}

fn check_openings(
    points: &[WorldPoint],
    closed: bool,
    openings: &[Opening],
) -> Result<(), WallError> {
    let lengths: Vec<f32> = segments_of(points, closed)
        .map(|segment| segment.length())
        .collect();
    let mut seen = HashSet::new();
    for opening in openings {
        if !seen.insert(opening.id) {
            return Err(WallError::DuplicateOpeningId { id: opening.id });
        }
        check_fits(opening, &lengths)?;
    }
    check_overlaps(openings, &lengths)
}

fn check_fits(opening: &Opening, lengths: &[f32]) -> Result<(), WallError> {
    let segment = opening.segment;
    let Some(&length) = lengths.get(segment) else {
        return Err(WallError::SegmentOutOfRange {
            segment,
            count: lengths.len(),
        });
    };
    let (start, end) = opening_span(opening, length);
    if start < -FIT_TOLERANCE || end > length + FIT_TOLERANCE {
        return Err(WallError::OpeningDoesNotFit {
            segment,
            length,
            needed: opening.width.get(),
        });
    }
    Ok(())
}

fn check_overlaps(openings: &[Opening], lengths: &[f32]) -> Result<(), WallError> {
    for (index, first) in openings.iter().enumerate() {
        for second in openings.iter().skip(index + 1) {
            if first.segment == second.segment && spans_overlap(first, second, lengths) {
                return Err(WallError::OverlappingOpenings {
                    segment: first.segment,
                    first: first.id,
                    second: second.id,
                });
            }
        }
    }
    Ok(())
}

fn spans_overlap(first: &Opening, second: &Opening, lengths: &[f32]) -> bool {
    let length = lengths.get(first.segment).copied().unwrap_or_default();
    let (first_start, first_end) = opening_span(first, length);
    let (second_start, second_end) = opening_span(second, length);
    first_start < second_end - FIT_TOLERANCE && second_start < first_end - FIT_TOLERANCE
}

#[cfg(test)]
mod tests;
