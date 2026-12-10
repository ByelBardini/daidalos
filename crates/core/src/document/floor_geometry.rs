//! O que um item da camada de Chão cobre: forma, traço de pincel ou células.

use std::collections::HashSet;

use serde::{Deserialize, Serialize, Serializer};
use thiserror::Error;

use super::brush::{BrushError, BrushPath, BrushWidth, Softness};
use crate::geometry::{
    CellCoord, ShapeError, ShapeGeometry, ShapeView, WorldPoint, WorldRect, distance_to_polyline,
    distance_to_ring,
};

/// Passos da bisseção que acha o ponto da elipse mais perto: 32 esgotam a
/// precisão de `f32` no quarto de volta.
const ELLIPSE_STEPS: u8 = 32;

/// Células pintadas de uma vez: pelo menos uma, sem repetir, na ordem dada.
///
/// No JSON é a lista `[[0,0],[1,0]]`; ler passa pelo construtor.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::CellSet;
/// use daidalos_core::geometry::CellCoord;
///
/// let patch = CellSet::new(vec![CellCoord::new(0, 0), CellCoord::new(1, 0)])?;
/// assert_eq!(patch.cells().len(), 2);
/// # Ok::<(), daidalos_core::document::CellSetError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<CellCoord>", into = "Vec<CellCoord>")]
pub struct CellSet(Vec<CellCoord>);

/// Conjunto de células recusado.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::CellSet;
///
/// let refused = CellSet::new(vec![]).unwrap_err();
/// assert_eq!(refused.to_string(), "cell patch must have >= 1 cell, got 0");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum CellSetError {
    /// Nenhuma célula.
    #[error("cell patch must have >= 1 cell, got 0")]
    Empty,
    /// A mesma célula veio duas vezes.
    #[error("cell patch has duplicate cell ({x}, {y})")]
    Duplicate {
        /// Coluna da célula repetida.
        x: i32,
        /// Linha da célula repetida.
        y: i32,
    },
}

/// A área de um item de chão. Cada variante já é válida pelo próprio tipo.
///
/// No JSON tem a etiqueta `kind`: `rect`, `ellipse` e `polygon` como em
/// [`ShapeGeometry`], mais
/// `{"kind":"brush","points":[[0,0],[2,1]],"width":2.0,"softness":0.5}` e
/// `{"kind":"cells","cells":[[0,0],[1,0]]}`.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{CellSet, FloorGeometry};
/// use daidalos_core::geometry::{CellCoord, WorldPoint};
///
/// let tile = FloorGeometry::Cells(CellSet::new(vec![CellCoord::new(0, 0)])?);
/// assert!(tile.contains(WorldPoint::new(0.5, 0.5)?));
/// assert!(tile.shape().is_none());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(try_from = "RawFloorGeometry")]
pub enum FloorGeometry {
    /// Retângulo, elipse ou polígono.
    Shape(ShapeGeometry),
    /// Traço de pincel.
    Brush(BrushPath),
    /// Células inteiras do grid.
    Cells(CellSet),
}

impl CellSet {
    /// As células na ordem dada.
    ///
    /// # Errors
    ///
    /// [`CellSetError::Empty`] sem nenhuma; [`CellSetError::Duplicate`] com a
    /// primeira que se repete.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::CellSet;
    /// use daidalos_core::geometry::CellCoord;
    ///
    /// let twice = CellSet::new(vec![CellCoord::new(2, -3), CellCoord::new(2, -3)]);
    /// assert_eq!(twice.unwrap_err().to_string(), "cell patch has duplicate cell (2, -3)");
    /// ```
    pub fn new(cells: Vec<CellCoord>) -> Result<Self, CellSetError> {
        if cells.is_empty() {
            return Err(CellSetError::Empty);
        }
        let mut seen = HashSet::with_capacity(cells.len());
        if let Some(twice) = cells.iter().find(|&&cell| !seen.insert(cell)) {
            let (x, y) = (twice.x(), twice.y());
            return Err(CellSetError::Duplicate { x, y });
        }
        Ok(Self(cells))
    }

    /// As células; sempre pelo menos uma.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::CellSet;
    /// use daidalos_core::geometry::CellCoord;
    ///
    /// let patch = CellSet::new(vec![CellCoord::new(4, 1)])?;
    /// assert_eq!(patch.cells(), [CellCoord::new(4, 1)]);
    /// # Ok::<(), daidalos_core::document::CellSetError>(())
    /// ```
    #[must_use]
    pub fn cells(&self) -> &[CellCoord] {
        &self.0
    }
}

impl TryFrom<Vec<CellCoord>> for CellSet {
    type Error = CellSetError;

    fn try_from(cells: Vec<CellCoord>) -> Result<Self, Self::Error> {
        Self::new(cells)
    }
}

impl From<CellSet> for Vec<CellCoord> {
    fn from(set: CellSet) -> Self {
        set.0
    }
}

impl FloorGeometry {
    /// A caixa alinhada aos eixos que envolve a área; o traço inclui meia
    /// largura em volta do caminho.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{BrushPath, BrushWidth, FloorGeometry, Softness};
    /// use daidalos_core::geometry::WorldPoint;
    ///
    /// let dab = BrushPath::new(vec![WorldPoint::new(1.0, 1.0)?], BrushWidth::DEFAULT, Softness::DEFAULT)?;
    /// let bounds = FloorGeometry::Brush(dab).bounds();
    /// assert_eq!((bounds.width(), bounds.height()), (2.0, 2.0));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn bounds(&self) -> WorldRect {
        match self {
            Self::Shape(shape) => shape.bounds(),
            Self::Brush(path) => stroke_bounds(path),
            Self::Cells(set) => cells_bounds(set),
        }
    }

    /// Se o ponto cai dentro, borda incluída.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::FloorGeometry;
    /// use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
    ///
    /// let well = ShapeGeometry::ellipse(WorldPoint::new(5.0, 4.0)?, 1.5, 1.5)?;
    /// assert!(FloorGeometry::from(well).contains(WorldPoint::new(5.0, 4.0)?));
    /// # Ok::<(), daidalos_core::geometry::ShapeError>(())
    /// ```
    #[must_use]
    pub fn contains(&self, point: WorldPoint) -> bool {
        match self {
            Self::Shape(shape) => shape.contains(point),
            Self::Brush(path) => stroke_distance(path, point) <= 0.0,
            Self::Cells(set) => set.cells().iter().any(|cell| cell.bounds().contains(point)),
        }
    }

    /// Distância em células do ponto até a área; 0 dentro dela.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{CellSet, FloorGeometry};
    /// use daidalos_core::geometry::{CellCoord, WorldPoint};
    ///
    /// let tile = FloorGeometry::Cells(CellSet::new(vec![CellCoord::new(0, 0)])?);
    /// assert_eq!(tile.distance_to(WorldPoint::new(3.0, 0.5)?), 2.0);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn distance_to(&self, point: WorldPoint) -> f32 {
        match self {
            Self::Shape(shape) => shape_distance(shape, point),
            Self::Brush(path) => stroke_distance(path, point),
            Self::Cells(set) => set
                .cells()
                .iter()
                .map(|cell| rect_distance(cell.bounds(), point))
                .fold(f32::INFINITY, f32::min),
        }
    }

    /// A forma geométrica, ou `None` no traço e nas células.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::FloorGeometry;
    /// use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
    ///
    /// let well = ShapeGeometry::ellipse(WorldPoint::new(5.0, 4.0)?, 1.5, 1.5)?;
    /// assert_eq!(FloorGeometry::from(well.clone()).shape(), Some(&well));
    /// # Ok::<(), daidalos_core::geometry::ShapeError>(())
    /// ```
    #[must_use]
    pub const fn shape(&self) -> Option<&ShapeGeometry> {
        match self {
            Self::Shape(shape) => Some(shape),
            Self::Brush(_) | Self::Cells(_) => None,
        }
    }
}

impl From<ShapeGeometry> for FloorGeometry {
    fn from(shape: ShapeGeometry) -> Self {
        Self::Shape(shape)
    }
}

fn stroke_bounds(path: &BrushPath) -> WorldRect {
    let half = path.width().get() / 2.0;
    let first = dab_bounds(path.points()[0], half);
    path.points()
        .iter()
        .fold(first, |all, &at| all.union(dab_bounds(at, half)))
}

/// A caixa da bolinha de raio `half` em volta de um ponto do traço.
#[expect(
    clippy::expect_used,
    reason = "somar <= 5 células a um f32 finito continua finito"
)]
fn dab_bounds(at: WorldPoint, half: f32) -> WorldRect {
    let corner = |delta: f32| {
        at.offset(delta, delta)
            .expect("adding <= 5 cells to a finite f32 stays finite")
    };
    WorldRect::from_corners(corner(-half), corner(half))
}

fn cells_bounds(set: &CellSet) -> WorldRect {
    let first = set.cells()[0].bounds();
    set.cells()
        .iter()
        .fold(first, |all, cell| all.union(cell.bounds()))
}

fn stroke_distance(path: &BrushPath, point: WorldPoint) -> f32 {
    (distance_to_polyline(path.points(), point) - path.width().get() / 2.0).max(0.0)
}

fn rect_distance(rect: WorldRect, point: WorldPoint) -> f32 {
    let dx = (rect.min().x() - point.x()).max(point.x() - rect.max().x());
    let dy = (rect.min().y() - point.y()).max(point.y() - rect.max().y());
    dx.max(0.0).hypot(dy.max(0.0))
}

fn shape_distance(shape: &ShapeGeometry, point: WorldPoint) -> f32 {
    if shape.contains(point) {
        return 0.0;
    }
    match shape.view() {
        ShapeView::Rect(rect) => rect_distance(rect, point),
        ShapeView::Ellipse { center, rx, ry } => {
            let from_center = (
                (point.x() - center.x()).abs(),
                (point.y() - center.y()).abs(),
            );
            ellipse_distance((rx, ry), from_center)
        }
        ShapeView::Polygon(points) => distance_to_ring(points, point),
    }
}

/// Distância de um ponto de fora à elipse de raios `(a, b)`, com o ponto
/// dobrado para o primeiro quadrante: bisseção no ângulo onde a derivada da
/// distância ao ponto `(a·cos t, b·sen t)` troca de sinal.
fn ellipse_distance((a, b): (f32, f32), (px, py): (f32, f32)) -> f32 {
    let (mut low, mut high) = (0.0, std::f32::consts::FRAC_PI_2);
    for _ in 0..ELLIPSE_STEPS {
        let middle = f32::midpoint(low, high);
        let (sin, cos) = middle.sin_cos();
        let slope = (b * b - a * a) * cos * sin + px * a * sin - py * b * cos;
        (low, high) = if slope < 0.0 {
            (middle, high)
        } else {
            (low, middle)
        };
    }
    let (sin, cos) = low.sin_cos();
    (a * cos - px).hypot(b * sin - py)
}

/// O traço e as células como gravados: a etiqueta `kind` mais os campos. A
/// forma não passa por aqui, grava-se sozinha.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum PaintedOutput<'geometry> {
    Brush(&'geometry BrushPath),
    Cells { cells: &'geometry CellSet },
}

impl Serialize for FloorGeometry {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Shape(shape) => shape.serialize(serializer),
            Self::Brush(path) => PaintedOutput::Brush(path).serialize(serializer),
            Self::Cells(cells) => PaintedOutput::Cells { cells }.serialize(serializer),
        }
    }
}

/// A geometria como gravada. Repete os campos das três formas porque um enum
/// `untagged` por cima do [`ShapeGeometry`] esconderia o erro do construtor.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum RawFloorGeometry {
    Rect {
        min: WorldPoint,
        max: WorldPoint,
    },
    Ellipse {
        center: WorldPoint,
        radii: [f32; 2],
    },
    Polygon {
        points: Vec<WorldPoint>,
    },
    Brush {
        points: Vec<WorldPoint>,
        width: BrushWidth,
        softness: Softness,
    },
    Cells {
        cells: CellSet,
    },
}

#[derive(Debug, Error)]
enum RawFloorGeometryError {
    #[error(transparent)]
    Shape(#[from] ShapeError),
    #[error(transparent)]
    Brush(#[from] BrushError),
}

impl TryFrom<RawFloorGeometry> for FloorGeometry {
    type Error = RawFloorGeometryError;

    fn try_from(raw: RawFloorGeometry) -> Result<Self, Self::Error> {
        let geometry = match raw {
            RawFloorGeometry::Rect { min, max } => {
                ShapeGeometry::rect(WorldRect::from_corners(min, max))?.into()
            }
            RawFloorGeometry::Ellipse { center, radii } => {
                ShapeGeometry::ellipse(center, radii[0], radii[1])?.into()
            }
            RawFloorGeometry::Polygon { points } => ShapeGeometry::polygon(points)?.into(),
            RawFloorGeometry::Brush {
                points,
                width,
                softness,
            } => Self::Brush(BrushPath::new(points, width, softness)?),
            RawFloorGeometry::Cells { cells } => Self::Cells(cells),
        };
        Ok(geometry)
    }
}

#[cfg(test)]
mod tests;
