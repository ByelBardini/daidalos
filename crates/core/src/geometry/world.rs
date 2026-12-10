use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::WorldRect;

/// Menor `i32` como `f32` (exato: é -2³¹).
const I32_LOWER_F32: f32 = -2_147_483_648.0;
/// Primeiro `f32` acima do maior `i32` (2³¹); `i32::MAX` não cabe exato em `f32`.
const I32_UPPER_EXCLUSIVE_F32: f32 = 2_147_483_648.0;

/// Ponto no mundo do mapa, em células: `(1.5, 0.0)` é o meio da segunda
/// célula da primeira linha. Sempre finito.
///
/// # Examples
///
/// ```
/// use daidalos_core::geometry::WorldPoint;
///
/// let point = WorldPoint::new(1.5, -2.0)?;
/// assert_eq!((point.x(), point.y()), (1.5, -2.0));
/// # Ok::<(), daidalos_core::geometry::WorldError>(())
/// ```
///
/// No JSON é o par `[x, y]`; coordenada não finita falha ao ler.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "[f32; 2]", into = "[f32; 2]")]
pub struct WorldPoint {
    x: f32,
    y: f32,
}

/// Célula do grid: coluna `x` e linha `y`, inteiras, negativas incluídas.
///
/// # Examples
///
/// ```
/// use daidalos_core::geometry::{CellCoord, WorldPoint};
///
/// let cell = CellCoord::containing(WorldPoint::new(-0.5, 2.99)?)?;
/// assert_eq!(cell, CellCoord::new(-1, 2));
/// # Ok::<(), daidalos_core::geometry::WorldError>(())
/// ```
///
/// No JSON é o par `[x, y]` de inteiros.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(from = "[i32; 2]", into = "[i32; 2]")]
pub struct CellCoord {
    x: i32,
    y: i32,
}

/// Ponto do mundo inválido, citando as coordenadas recebidas.
///
/// # Examples
///
/// ```
/// use daidalos_core::geometry::{WorldError, WorldPoint};
///
/// let refused = WorldPoint::new(f32::NAN, 0.0);
/// assert!(matches!(refused, Err(WorldError::NonFinite { .. })));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Error)]
pub enum WorldError {
    /// Alguma coordenada é `NaN` ou infinita.
    #[error("world point must have finite coordinates, got ({x}, {y})")]
    NonFinite {
        /// Coordenada horizontal recebida.
        x: f32,
        /// Coordenada vertical recebida.
        y: f32,
    },
    /// O ponto cai numa célula fora do alcance de `i32`.
    #[error("world point must lie within i32 cell range, got ({x}, {y})")]
    OutOfCellRange {
        /// Coordenada horizontal recebida.
        x: f32,
        /// Coordenada vertical recebida.
        y: f32,
    },
}

impl WorldPoint {
    /// Aceita coordenadas finitas; recusa `NaN` e infinito citando o ponto.
    ///
    /// # Errors
    ///
    /// [`WorldError::NonFinite`] quando `x` ou `y` não é finito.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::WorldPoint;
    ///
    /// assert!(WorldPoint::new(0.0, 0.0).is_ok());
    /// assert!(WorldPoint::new(f32::INFINITY, 0.0).is_err());
    /// ```
    pub fn new(x: f32, y: f32) -> Result<Self, WorldError> {
        if !x.is_finite() || !y.is_finite() {
            return Err(WorldError::NonFinite { x, y });
        }
        Ok(Self { x, y })
    }

    /// Coordenada horizontal, em células.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::WorldPoint;
    ///
    /// assert_eq!(WorldPoint::new(3.0, 4.0)?.x(), 3.0);
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    #[must_use]
    pub const fn x(self) -> f32 {
        self.x
    }

    /// Coordenada vertical, em células.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::WorldPoint;
    ///
    /// assert_eq!(WorldPoint::new(3.0, 4.0)?.y(), 4.0);
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    #[must_use]
    pub const fn y(self) -> f32 {
        self.y
    }

    /// O ponto deslocado por `(dx, dy)` células.
    ///
    /// # Errors
    ///
    /// [`WorldError::NonFinite`] quando o deslocamento é não finito ou a soma
    /// passa do alcance de `f32`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::WorldPoint;
    ///
    /// let moved = WorldPoint::new(1.0, 1.0)?.offset(2.0, -0.5)?;
    /// assert_eq!(moved, WorldPoint::new(3.0, 0.5)?);
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    pub fn offset(self, dx: f32, dy: f32) -> Result<Self, WorldError> {
        Self::new(self.x + dx, self.y + dy)
    }
}

impl TryFrom<[f32; 2]> for WorldPoint {
    type Error = WorldError;

    fn try_from([x, y]: [f32; 2]) -> Result<Self, Self::Error> {
        Self::new(x, y)
    }
}

impl From<WorldPoint> for [f32; 2] {
    fn from(point: WorldPoint) -> Self {
        [point.x, point.y]
    }
}

impl CellCoord {
    /// Monta a célula pela coluna e linha.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::CellCoord;
    ///
    /// assert_eq!(CellCoord::new(2, -3).x(), 2);
    /// ```
    #[must_use]
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    /// A célula que contém o ponto: arredonda cada coordenada para baixo, então
    /// `-0.5` cai na célula `-1`.
    ///
    /// # Errors
    ///
    /// [`WorldError::OutOfCellRange`] quando a célula passaria do alcance de `i32`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::{CellCoord, WorldPoint};
    ///
    /// let cell = CellCoord::containing(WorldPoint::new(0.0, 0.0)?)?;
    /// assert_eq!(cell, CellCoord::new(0, 0));
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    pub fn containing(point: WorldPoint) -> Result<Self, WorldError> {
        let out_of_range = WorldError::OutOfCellRange {
            x: point.x,
            y: point.y,
        };
        let x = floor_to_i32(point.x).ok_or(out_of_range)?;
        let y = floor_to_i32(point.y).ok_or(out_of_range)?;
        Ok(Self { x, y })
    }

    /// O quadrado que a célula ocupa no mundo, de `(x, y)` a `(x+1, y+1)`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::{CellCoord, WorldPoint};
    ///
    /// let square = CellCoord::new(2, -3).bounds();
    /// assert_eq!(square.min(), WorldPoint::new(2.0, -3.0)?);
    /// assert_eq!(square.max(), WorldPoint::new(3.0, -2.0)?);
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    #[must_use]
    pub fn bounds(self) -> WorldRect {
        let (x, y) = (nearest_f32(self.x), nearest_f32(self.y));
        let (min, max) = (
            WorldPoint { x, y },
            WorldPoint {
                x: x + 1.0,
                y: y + 1.0,
            },
        );
        WorldRect::from_corners(min, max)
    }

    /// Coluna da célula.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::CellCoord;
    ///
    /// assert_eq!(CellCoord::new(2, -3).x(), 2);
    /// ```
    #[must_use]
    pub const fn x(self) -> i32 {
        self.x
    }

    /// Linha da célula.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::CellCoord;
    ///
    /// assert_eq!(CellCoord::new(2, -3).y(), -3);
    /// ```
    #[must_use]
    pub const fn y(self) -> i32 {
        self.y
    }
}

impl From<[i32; 2]> for CellCoord {
    fn from([x, y]: [i32; 2]) -> Self {
        Self::new(x, y)
    }
}

impl From<CellCoord> for [i32; 2] {
    fn from(cell: CellCoord) -> Self {
        [cell.x, cell.y]
    }
}

/// O `f32` mais próximo do inteiro: exato até 2²⁴ células, finito sempre.
fn nearest_f32(value: i32) -> f32 {
    #[expect(
        clippy::as_conversions,
        clippy::cast_precision_loss,
        reason = "arredonda para o f32 mais próximo; não trunca nem dá a volta"
    )]
    let nearest = value as f32;
    nearest
}

/// `floor` de um `f32` finito como `i32`, ou `None` fora do alcance.
fn floor_to_i32(value: f32) -> Option<i32> {
    let floored = value.floor();
    if !(I32_LOWER_F32..I32_UPPER_EXCLUSIVE_F32).contains(&floored) {
        return None;
    }
    // A std não tem `TryFrom<f32>` para inteiro; a faixa conferida acima e o
    // `floor` garantem que o `as` não trunca nem satura.
    #[expect(
        clippy::as_conversions,
        clippy::cast_possible_truncation,
        reason = "faixa de i32 conferida e valor já inteiro pelo floor"
    )]
    let whole = floored as i32;
    Some(whole)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell_of(x: f32, y: f32) -> Result<CellCoord, WorldError> {
        CellCoord::containing(WorldPoint::new(x, y).unwrap())
    }

    #[test]
    fn containing_floors_negative_and_fractional_coordinates() {
        assert_eq!(cell_of(-0.5, 2.99), Ok(CellCoord::new(-1, 2)));
    }

    #[test]
    fn containing_maps_the_origin_to_cell_zero() {
        assert_eq!(cell_of(0.0, 0.0), Ok(CellCoord::new(0, 0)));
    }

    #[test]
    fn containing_reaches_the_i32_bounds() {
        assert_eq!(
            cell_of(-2_147_483_648.0, 0.0),
            Ok(CellCoord::new(i32::MIN, 0))
        );
        assert_eq!(
            cell_of(2_147_483_520.0, 0.0),
            Ok(CellCoord::new(2_147_483_520, 0))
        );
    }

    #[test]
    fn containing_refuses_points_beyond_i32_citing_them() {
        for (x, y) in [(2_147_483_648.0, 0.0), (0.0, -3.0e9)] {
            let message = cell_of(x, y).unwrap_err().to_string();
            assert!(message.contains(&format!("({x}, {y})")), "{message}");
            assert!(message.contains("i32"), "{message}");
        }
    }

    #[test]
    fn world_point_refuses_non_finite_citing_the_value() {
        for (x, y) in [(f32::NAN, 0.0), (0.0, f32::NEG_INFINITY)] {
            let message = WorldPoint::new(x, y).unwrap_err().to_string();
            assert!(message.contains(&format!("({x}, {y})")), "{message}");
            assert!(message.contains("finite"), "{message}");
        }
    }

    #[test]
    fn offset_moves_the_point_and_refuses_overflow() {
        let point = WorldPoint::new(1.0, 1.0).unwrap();
        assert_eq!(point.offset(2.0, -1.0), WorldPoint::new(3.0, 0.0));
        let far = WorldPoint::new(f32::MAX, 0.0).unwrap();
        assert!(matches!(
            far.offset(f32::MAX, 0.0),
            Err(WorldError::NonFinite { .. })
        ));
        assert!(point.offset(f32::NAN, 0.0).is_err());
    }

    #[test]
    fn world_point_serializes_as_a_pair() {
        let point = WorldPoint::new(1.5, -2.0).unwrap();
        let json = serde_json::to_string(&point).unwrap();
        assert_eq!(json, "[1.5,-2.0]");
        assert_eq!(serde_json::from_str::<WorldPoint>(&json).unwrap(), point);
    }

    #[test]
    fn world_point_refuses_non_finite_json() {
        assert!(serde_json::from_str::<WorldPoint>("[1e40, 0]").is_err());
        assert!(serde_json::from_str::<WorldPoint>("[1, 2, 3]").is_err());
    }

    #[test]
    fn cell_bounds_go_one_cell_right_and_down() {
        let square = CellCoord::new(-2, 5).bounds();
        assert_eq!(square.min(), WorldPoint::new(-2.0, 5.0).unwrap());
        assert_eq!(square.max(), WorldPoint::new(-1.0, 6.0).unwrap());
    }

    #[test]
    fn cell_serializes_as_a_pair_of_integers() {
        let cell = CellCoord::new(3, -7);
        let json = serde_json::to_string(&cell).unwrap();
        assert_eq!(json, "[3,-7]");
        assert_eq!(serde_json::from_str::<CellCoord>(&json).unwrap(), cell);
        assert!(serde_json::from_str::<CellCoord>("[1.5,0]").is_err());
    }

    #[test]
    fn world_point_keeps_its_coordinates() {
        let point = WorldPoint::new(1.5, -2.25).unwrap();
        assert_eq!(point, WorldPoint::new(1.5, -2.25).unwrap());
        assert_eq!(CellCoord::containing(point), Ok(CellCoord::new(1, -3)));
    }
}
