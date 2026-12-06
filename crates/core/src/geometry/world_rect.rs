use serde::{Deserialize, Serialize};

use super::WorldPoint;

/// Caixa alinhada aos eixos no mundo do mapa, em células: `min` é o canto de
/// menor `x` e `y`, `max` o de maior. Pode ter largura ou altura 0.
///
/// No JSON é `{"min":[x,y],"max":[x,y]}`; cantos trocados são normalizados ao ler.
///
/// # Examples
///
/// ```
/// use daidalos_core::geometry::{WorldPoint, WorldRect};
///
/// let rect = WorldRect::from_corners(WorldPoint::new(9.0, 7.0)?, WorldPoint::new(1.0, 1.0)?);
/// assert_eq!((rect.width(), rect.height()), (8.0, 6.0));
/// # Ok::<(), daidalos_core::geometry::WorldError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(from = "RawWorldRect")]
pub struct WorldRect {
    min: WorldPoint,
    max: WorldPoint,
}

/// A caixa como gravada, antes de normalizar os cantos.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawWorldRect {
    min: WorldPoint,
    max: WorldPoint,
}

impl From<RawWorldRect> for WorldRect {
    fn from(raw: RawWorldRect) -> Self {
        Self::from_corners(raw.min, raw.max)
    }
}

impl WorldRect {
    /// A caixa entre dois cantos quaisquer: pega o menor e o maior de cada eixo.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::{WorldPoint, WorldRect};
    ///
    /// let rect = WorldRect::from_corners(WorldPoint::new(2.0, 0.0)?, WorldPoint::new(0.0, 3.0)?);
    /// assert_eq!(rect.min(), WorldPoint::new(0.0, 0.0)?);
    /// assert_eq!(rect.max(), WorldPoint::new(2.0, 3.0)?);
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    #[must_use]
    pub fn from_corners(a: WorldPoint, b: WorldPoint) -> Self {
        Self {
            min: corner(a.x().min(b.x()), a.y().min(b.y()), a),
            max: corner(a.x().max(b.x()), a.y().max(b.y()), b),
        }
    }

    /// O canto de menor `x` e `y`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::{WorldPoint, WorldRect};
    ///
    /// let point = WorldPoint::new(1.0, 2.0)?;
    /// assert_eq!(WorldRect::from_corners(point, point).min(), point);
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    #[must_use]
    pub const fn min(self) -> WorldPoint {
        self.min
    }

    /// O canto de maior `x` e `y`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::{WorldPoint, WorldRect};
    ///
    /// let point = WorldPoint::new(1.0, 2.0)?;
    /// assert_eq!(WorldRect::from_corners(point, point).max(), point);
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    #[must_use]
    pub const fn max(self) -> WorldPoint {
        self.max
    }

    /// Largura em células (`max.x − min.x`, nunca negativa).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::{WorldPoint, WorldRect};
    ///
    /// let rect = WorldRect::from_corners(WorldPoint::new(0.0, 0.0)?, WorldPoint::new(4.0, 1.0)?);
    /// assert_eq!(rect.width(), 4.0);
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    #[must_use]
    pub fn width(self) -> f32 {
        self.max.x() - self.min.x()
    }

    /// Altura em células (`max.y − min.y`, nunca negativa).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::{WorldPoint, WorldRect};
    ///
    /// let rect = WorldRect::from_corners(WorldPoint::new(0.0, 0.0)?, WorldPoint::new(4.0, 1.0)?);
    /// assert_eq!(rect.height(), 1.0);
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    #[must_use]
    pub fn height(self) -> f32 {
        self.max.y() - self.min.y()
    }

    /// O centro da caixa.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::{WorldPoint, WorldRect};
    ///
    /// let rect = WorldRect::from_corners(WorldPoint::new(1.0, 1.0)?, WorldPoint::new(9.0, 7.0)?);
    /// assert_eq!(rect.center(), WorldPoint::new(5.0, 4.0)?);
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    #[must_use]
    pub fn center(self) -> WorldPoint {
        // Somar as metades não estoura nem perto de `f32::MAX`; `(min + max) / 2` estouraria.
        let x = self.min.x() / 2.0 + self.max.x() / 2.0;
        let y = self.min.y() / 2.0 + self.max.y() / 2.0;
        corner(x, y, self.min)
    }

    /// A menor caixa que contém as duas.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::{WorldPoint, WorldRect};
    ///
    /// let origin = WorldPoint::new(0.0, 0.0)?;
    /// let far = WorldPoint::new(3.0, 2.0)?;
    /// let union = WorldRect::from_corners(origin, origin).union(WorldRect::from_corners(far, far));
    /// assert_eq!(union, WorldRect::from_corners(origin, far));
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    #[must_use]
    pub fn union(self, other: Self) -> Self {
        Self {
            min: Self::from_corners(self.min, other.min).min,
            max: Self::from_corners(self.max, other.max).max,
        }
    }

    /// Se as caixas se tocam; borda encostando conta.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::{WorldPoint, WorldRect};
    ///
    /// let left = WorldRect::from_corners(WorldPoint::new(0.0, 0.0)?, WorldPoint::new(1.0, 1.0)?);
    /// let right = WorldRect::from_corners(WorldPoint::new(1.0, 0.0)?, WorldPoint::new(2.0, 1.0)?);
    /// assert!(left.intersects(right));
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    #[must_use]
    pub fn intersects(self, other: Self) -> bool {
        self.min.x() <= other.max.x()
            && other.min.x() <= self.max.x()
            && self.min.y() <= other.max.y()
            && other.min.y() <= self.max.y()
    }

    /// Se o ponto cai dentro da caixa; borda inclusa.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::{WorldPoint, WorldRect};
    ///
    /// let rect = WorldRect::from_corners(WorldPoint::new(0.0, 0.0)?, WorldPoint::new(2.0, 2.0)?);
    /// assert!(rect.contains(WorldPoint::new(2.0, 0.0)?));
    /// assert!(!rect.contains(WorldPoint::new(2.1, 0.0)?));
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    #[must_use]
    pub fn contains(self, point: WorldPoint) -> bool {
        (self.min.x()..=self.max.x()).contains(&point.x())
            && (self.min.y()..=self.max.y()).contains(&point.y())
    }
}

/// Ponto de coordenadas que já são finitas (vêm de pontos válidos); `fallback`
/// só seria usado se essa garantia quebrasse.
fn corner(x: f32, y: f32, fallback: WorldPoint) -> WorldPoint {
    WorldPoint::new(x, y).unwrap_or(fallback)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).unwrap()
    }

    fn rect(a: (f32, f32), b: (f32, f32)) -> WorldRect {
        WorldRect::from_corners(point(a.0, a.1), point(b.0, b.1))
    }

    #[test]
    fn from_corners_normalizes_and_measures() {
        let normalized = rect((9.0, 7.0), (1.0, 1.0));
        assert_eq!(normalized.min(), point(1.0, 1.0));
        assert_eq!(normalized.max(), point(9.0, 7.0));
        assert_eq!((normalized.width(), normalized.height()), (8.0, 6.0));
        assert_eq!(normalized.center(), point(5.0, 4.0));
    }

    #[test]
    fn from_corners_accepts_zero_width() {
        let flat = rect((1.0, 1.0), (1.0, 3.0));
        assert_eq!((flat.width(), flat.height()), (0.0, 2.0));
    }

    #[test]
    fn center_does_not_overflow_near_the_float_limit() {
        let huge = rect((f32::MAX, f32::MAX), (-f32::MAX, 0.0));
        assert_eq!(huge.center(), point(0.0, f32::MAX / 2.0));
    }

    #[test]
    fn union_covers_both_boxes() {
        let union = rect((0.0, 0.0), (1.0, 1.0)).union(rect((3.0, -2.0), (4.0, 0.5)));
        assert_eq!(union, rect((0.0, -2.0), (4.0, 1.0)));
    }

    #[test]
    fn intersects_counts_touching_borders() {
        let left = rect((0.0, 0.0), (1.0, 1.0));
        let corner = rect((1.0, 1.0), (2.0, 2.0));
        assert!(left.intersects(corner));
        assert!(corner.intersects(left));
        assert!(!left.intersects(rect((1.1, 0.0), (2.0, 1.0))));
        assert!(!left.intersects(rect((0.0, 1.1), (1.0, 2.0))));
    }

    #[test]
    fn contains_includes_the_border() {
        let square = rect((0.0, 0.0), (2.0, 2.0));
        assert!(square.contains(point(0.0, 2.0)));
        assert!(square.contains(point(1.0, 1.0)));
        assert!(!square.contains(point(-0.1, 1.0)));
    }

    #[test]
    fn serializes_as_min_and_max() {
        let json = serde_json::to_string(&rect((1.0, 1.0), (9.0, 7.0))).unwrap();
        assert_eq!(json, r#"{"min":[1.0,1.0],"max":[9.0,7.0]}"#);
        let swapped: WorldRect = serde_json::from_str(r#"{"min":[9,7],"max":[1,1]}"#).unwrap();
        assert_eq!(swapped, rect((1.0, 1.0), (9.0, 7.0)));
    }

    #[test]
    fn refuses_unknown_fields_and_bad_points() {
        let extra = r#"{"min":[0,0],"max":[1,1],"z":0}"#;
        assert!(serde_json::from_str::<WorldRect>(extra).is_err());
        assert!(serde_json::from_str::<WorldRect>(r#"{"min":[1e40,0],"max":[1,1]}"#).is_err());
    }
}
