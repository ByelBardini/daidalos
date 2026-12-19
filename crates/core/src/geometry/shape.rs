use serde::{Deserialize, Serialize};
use thiserror::Error;

mod mirror;

use super::polygon::{contains_even_odd, signed_area};
use super::{WorldError, WorldPoint, WorldRect};

pub use mirror::MirrorAxis;

/// Geometria de uma forma de área: retângulo, elipse ou polígono, sempre
/// válida (área maior que 0). Construída só pelos construtores que recusam.
///
/// No JSON tem a etiqueta `kind`: `{"kind":"rect","min":[1,1],"max":[9,7]}`,
/// `{"kind":"ellipse","center":[5,4],"radii":[1.5,1.5]}`,
/// `{"kind":"polygon","points":[[9,3],[11,3],[11,1.5]]}`; ler passa pelo construtor.
///
/// # Examples
///
/// ```
/// use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
///
/// let well = ShapeGeometry::ellipse(WorldPoint::new(5.0, 4.0)?, 1.5, 1.5)?;
/// assert!(well.contains(WorldPoint::new(5.0, 4.0)?));
/// # Ok::<(), daidalos_core::geometry::ShapeError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawShape", into = "RawShape")]
pub struct ShapeGeometry {
    kind: ShapeKind,
    bounds: WorldRect,
}

/// O que distingue cada forma; o retângulo é a própria caixa.
#[derive(Debug, Clone, PartialEq)]
enum ShapeKind {
    Rect,
    Ellipse {
        center: WorldPoint,
        rx: f32,
        ry: f32,
    },
    Polygon(Vec<WorldPoint>),
}

/// A forma vista por quem desenha (o SVG do app, o render): só leitura.
///
/// # Examples
///
/// ```
/// use daidalos_core::geometry::{ShapeGeometry, ShapeView, WorldPoint};
///
/// let well = ShapeGeometry::ellipse(WorldPoint::new(5.0, 4.0)?, 1.5, 1.0)?;
/// assert!(matches!(well.view(), ShapeView::Ellipse { rx: 1.5, ry: 1.0, .. }));
/// # Ok::<(), daidalos_core::geometry::ShapeError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShapeView<'shape> {
    /// Retângulo alinhado aos eixos.
    Rect(WorldRect),
    /// Elipse alinhada aos eixos.
    Ellipse {
        /// Centro, em células.
        center: WorldPoint,
        /// Raio horizontal, em células.
        rx: f32,
        /// Raio vertical, em células.
        ry: f32,
    },
    /// Polígono fechado, pintado pela regra even-odd.
    Polygon(&'shape [WorldPoint]),
}

/// Forma recusada, citando o valor e a forma esperada.
///
/// # Examples
///
/// ```
/// use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
///
/// let refused = ShapeGeometry::ellipse(WorldPoint::new(0.0, 0.0)?, 1.5, 0.0).unwrap_err();
/// assert_eq!(refused.to_string(), "ellipse radii must be > 0 cells, got (1.5, 0)");
/// # Ok::<(), daidalos_core::geometry::WorldError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Error)]
pub enum ShapeError {
    /// Retângulo sem largura ou sem altura.
    #[error("rectangle must have width and height > 0 cells, got {width} × {height}")]
    Rect {
        /// Largura recebida, em células.
        width: f32,
        /// Altura recebida, em células.
        height: f32,
    },
    /// Elipse com raio `<= 0` ou não finito.
    #[error("ellipse radii must be > 0 cells, got ({rx}, {ry})")]
    Ellipse {
        /// Raio horizontal recebido.
        rx: f32,
        /// Raio vertical recebido.
        ry: f32,
    },
    /// Polígono com menos de 3 pontos distintos.
    #[error("polygon must have >= 3 distinct points, got {count}")]
    TooFewPoints {
        /// Quantos pontos distintos vieram.
        count: usize,
    },
    /// Polígono de área 0 (pontos colineares).
    #[error("polygon must have area > 0 cells², got {area}")]
    ZeroArea {
        /// Área calculada pelo shoelace, sem sinal.
        area: f32,
    },
    /// Algum ponto da forma sairia do mundo (não finito).
    #[error(transparent)]
    World(#[from] WorldError),
}

impl ShapeGeometry {
    /// Retângulo pela caixa; recusa largura ou altura `<= 0`.
    ///
    /// # Errors
    ///
    /// [`ShapeError::Rect`] com a largura e a altura recebidas.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::{ShapeGeometry, WorldPoint, WorldRect};
    ///
    /// let flat = WorldRect::from_corners(WorldPoint::new(1.0, 1.0)?, WorldPoint::new(1.0, 3.0)?);
    /// let refused = ShapeGeometry::rect(flat).unwrap_err();
    /// assert_eq!(refused.to_string(), "rectangle must have width and height > 0 cells, got 0 × 2");
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    pub fn rect(bounds: WorldRect) -> Result<Self, ShapeError> {
        let (width, height) = (bounds.width(), bounds.height());
        if !(width > 0.0 && height > 0.0) {
            return Err(ShapeError::Rect { width, height });
        }
        Ok(Self {
            kind: ShapeKind::Rect,
            bounds,
        })
    }

    /// Elipse alinhada aos eixos pelo centro e pelos raios; recusa raio `<= 0`
    /// ou não finito, e caixa que sairia do alcance de `f32`.
    ///
    /// # Errors
    ///
    /// [`ShapeError::Ellipse`] com os raios recebidos; [`ShapeError::World`]
    /// quando a caixa não é finita.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
    ///
    /// let well = ShapeGeometry::ellipse(WorldPoint::new(5.0, 4.0)?, 1.5, 1.0)?;
    /// assert_eq!(well.bounds().min(), WorldPoint::new(3.5, 3.0)?);
    /// # Ok::<(), daidalos_core::geometry::ShapeError>(())
    /// ```
    pub fn ellipse(center: WorldPoint, rx: f32, ry: f32) -> Result<Self, ShapeError> {
        if !(is_positive_finite(rx) && is_positive_finite(ry)) {
            return Err(ShapeError::Ellipse { rx, ry });
        }
        let bounds = WorldRect::from_corners(center.offset(-rx, -ry)?, center.offset(rx, ry)?);
        Ok(Self {
            kind: ShapeKind::Ellipse { center, rx, ry },
            bounds,
        })
    }

    /// Polígono fechado pelos pontos na ordem dada; recusa menos de 3 pontos
    /// distintos e área 0. Autointerseção é aceita (pintada por even-odd).
    ///
    /// # Errors
    ///
    /// [`ShapeError::TooFewPoints`] com a contagem de distintos;
    /// [`ShapeError::ZeroArea`] com a área calculada.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
    ///
    /// let corridor = ShapeGeometry::polygon(vec![
    ///     WorldPoint::new(9.0, 3.0)?,
    ///     WorldPoint::new(11.0, 3.0)?,
    ///     WorldPoint::new(11.0, 1.5)?,
    /// ])?;
    /// assert_eq!(corridor.bounds().width(), 2.0);
    /// # Ok::<(), daidalos_core::geometry::ShapeError>(())
    /// ```
    pub fn polygon(points: Vec<WorldPoint>) -> Result<Self, ShapeError> {
        let count = distinct_count(&points);
        let bounds = points_bounds(&points).filter(|_| count >= 3);
        let Some(bounds) = bounds else {
            return Err(ShapeError::TooFewPoints { count });
        };
        let area = signed_area(&points).abs();
        if area.is_nan() || area <= 0.0 {
            return Err(ShapeError::ZeroArea { area });
        }
        Ok(Self {
            kind: ShapeKind::Polygon(points),
            bounds,
        })
    }

    /// A forma para desenhar: tipo e medidas, sem poder mudar nada.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::{ShapeGeometry, ShapeView, WorldPoint, WorldRect};
    ///
    /// let room = WorldRect::from_corners(WorldPoint::new(1.0, 1.0)?, WorldPoint::new(9.0, 7.0)?);
    /// assert_eq!(ShapeGeometry::rect(room)?.view(), ShapeView::Rect(room));
    /// # Ok::<(), daidalos_core::geometry::ShapeError>(())
    /// ```
    #[must_use]
    pub fn view(&self) -> ShapeView<'_> {
        match &self.kind {
            ShapeKind::Rect => ShapeView::Rect(self.bounds),
            &ShapeKind::Ellipse { center, rx, ry } => ShapeView::Ellipse { center, rx, ry },
            ShapeKind::Polygon(points) => ShapeView::Polygon(points),
        }
    }

    /// A caixa alinhada aos eixos que envolve a forma.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
    ///
    /// let well = ShapeGeometry::ellipse(WorldPoint::new(5.0, 4.0)?, 1.5, 1.0)?;
    /// assert_eq!(well.bounds().max(), WorldPoint::new(6.5, 5.0)?);
    /// # Ok::<(), daidalos_core::geometry::ShapeError>(())
    /// ```
    #[must_use]
    pub const fn bounds(&self) -> WorldRect {
        self.bounds
    }

    /// Se o ponto cai dentro: retângulo com a borda, elipse pela equação
    /// (borda inclusa), polígono pela paridade even-odd.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
    ///
    /// let well = ShapeGeometry::ellipse(WorldPoint::new(5.0, 4.0)?, 1.5, 1.5)?;
    /// assert!(!well.contains(WorldPoint::new(6.6, 4.0)?));
    /// # Ok::<(), daidalos_core::geometry::ShapeError>(())
    /// ```
    #[must_use]
    pub fn contains(&self, point: WorldPoint) -> bool {
        match &self.kind {
            ShapeKind::Rect => self.bounds.contains(point),
            &ShapeKind::Ellipse { center, rx, ry } => {
                let dx = (point.x() - center.x()) / rx;
                let dy = (point.y() - center.y()) / ry;
                dx * dx + dy * dy <= 1.0
            }
            ShapeKind::Polygon(points) => contains_even_odd(points, point),
        }
    }

    /// A mesma forma deslocada por `(dx, dy)` células.
    ///
    /// # Errors
    ///
    /// [`ShapeError::World`] quando algum ponto sairia do alcance de `f32`; o
    /// erro do construtor quando o arredondamento achataria a forma.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
    ///
    /// let well = ShapeGeometry::ellipse(WorldPoint::new(5.0, 4.0)?, 1.5, 1.5)?;
    /// let moved = well.translated(2.0, -1.0)?;
    /// assert!(moved.contains(WorldPoint::new(7.0, 3.0)?));
    /// # Ok::<(), daidalos_core::geometry::ShapeError>(())
    /// ```
    pub fn translated(&self, dx: f32, dy: f32) -> Result<Self, ShapeError> {
        let map = AffineMap {
            from_origin: WorldPoint::new(0.0, 0.0)?,
            to_origin: WorldPoint::new(dx, dy)?,
            scale_x: 1.0,
            scale_y: 1.0,
        };
        self.mapped(&map)
    }

    /// A forma levada da caixa `from` para a caixa `to` pelo mapa afim de cada
    /// eixo (redimensionar a seleção): pontos, centro e raios escalam juntos.
    ///
    /// # Errors
    ///
    /// O erro do construtor quando o resultado degenera (caixa `to` de largura
    /// ou altura 0); [`ShapeError::World`] quando `from` não tem largura ou
    /// altura, ou algum ponto sairia do alcance de `f32`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::{ShapeGeometry, WorldPoint, WorldRect};
    ///
    /// let origin = WorldPoint::new(0.0, 0.0)?;
    /// let from = WorldRect::from_corners(origin, WorldPoint::new(2.0, 2.0)?);
    /// let to = WorldRect::from_corners(origin, WorldPoint::new(4.0, 2.0)?);
    /// let stretched = ShapeGeometry::rect(from)?.fitted(from, to)?;
    /// assert_eq!(stretched.bounds(), to);
    /// # Ok::<(), daidalos_core::geometry::ShapeError>(())
    /// ```
    pub fn fitted(&self, from: WorldRect, to: WorldRect) -> Result<Self, ShapeError> {
        self.mapped(&AffineMap::between(from, to))
    }

    /// Aplica o mapa em cada ponto e reconstrói pelo construtor, que recusa
    /// o resultado degenerado.
    fn mapped(&self, map: &AffineMap) -> Result<Self, ShapeError> {
        match &self.kind {
            ShapeKind::Rect => {
                let min = map.apply(self.bounds.min())?;
                Self::rect(WorldRect::from_corners(min, map.apply(self.bounds.max())?))
            }
            &ShapeKind::Ellipse { center, rx, ry } => Self::ellipse(
                map.apply(center)?,
                rx * map.scale_x.abs(),
                ry * map.scale_y.abs(),
            ),
            ShapeKind::Polygon(points) => {
                let moved = points.iter().map(|&point| map.apply(point));
                Self::polygon(moved.collect::<Result<_, _>>()?)
            }
        }
    }
}

/// Mapa afim por eixo: `to_origin + (p − from_origin) × escala`.
pub(crate) struct AffineMap {
    from_origin: WorldPoint,
    to_origin: WorldPoint,
    scale_x: f32,
    scale_y: f32,
}

impl AffineMap {
    /// O mapa que leva a caixa `from` na caixa `to`.
    pub(crate) fn between(from: WorldRect, to: WorldRect) -> Self {
        Self {
            from_origin: from.min(),
            to_origin: to.min(),
            scale_x: to.width() / from.width(),
            scale_y: to.height() / from.height(),
        }
    }

    pub(crate) fn apply(&self, point: WorldPoint) -> Result<WorldPoint, WorldError> {
        WorldPoint::new(
            self.to_origin.x() + (point.x() - self.from_origin.x()) * self.scale_x,
            self.to_origin.y() + (point.y() - self.from_origin.y()) * self.scale_y,
        )
    }
}

/// A forma como gravada no JSON, antes de passar pelo construtor.
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum RawShape {
    Rect { min: WorldPoint, max: WorldPoint },
    Ellipse { center: WorldPoint, radii: [f32; 2] },
    Polygon { points: Vec<WorldPoint> },
}

impl TryFrom<RawShape> for ShapeGeometry {
    type Error = ShapeError;

    fn try_from(raw: RawShape) -> Result<Self, Self::Error> {
        match raw {
            RawShape::Rect { min, max } => Self::rect(WorldRect::from_corners(min, max)),
            RawShape::Ellipse { center, radii } => Self::ellipse(center, radii[0], radii[1]),
            RawShape::Polygon { points } => Self::polygon(points),
        }
    }
}

impl From<ShapeGeometry> for RawShape {
    fn from(shape: ShapeGeometry) -> Self {
        match shape.kind {
            ShapeKind::Rect => Self::Rect {
                min: shape.bounds.min(),
                max: shape.bounds.max(),
            },
            ShapeKind::Ellipse { center, rx, ry } => Self::Ellipse {
                center,
                radii: [rx, ry],
            },
            ShapeKind::Polygon(points) => Self::Polygon { points },
        }
    }
}

fn is_positive_finite(value: f32) -> bool {
    value.is_finite() && value > 0.0
}

/// Quantos pontos diferentes há (o repetido conta uma vez).
fn distinct_count(points: &[WorldPoint]) -> usize {
    points
        .iter()
        .enumerate()
        .filter(|&(index, point)| !points[..index].contains(point))
        .count()
}

/// A caixa dos pontos; `None` sem nenhum ponto.
fn points_bounds(points: &[WorldPoint]) -> Option<WorldRect> {
    points
        .iter()
        .map(|&point| WorldRect::from_corners(point, point))
        .reduce(WorldRect::union)
}

#[cfg(test)]
mod tests;
