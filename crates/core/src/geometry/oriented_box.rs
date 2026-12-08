use super::{WorldPoint, WorldRect};

/// Folga da borda em células: o seno e o cosseno de 90° não saem exatos em `f32`.
const BORDER_TOLERANCE: f32 = 1e-4;

/// Caixa girada em torno do próprio centro, em células. Os graus crescem de
/// `+x` para `+y` (horário na tela, o mesmo sentido do `rotate` do SVG).
///
/// # Examples
///
/// ```
/// use daidalos_core::geometry::{OrientedBox, WorldPoint};
///
/// let center = WorldPoint::new(0.0, 0.0)?;
/// let standing = OrientedBox::new(center, 1.0, 0.5, 90.0);
/// assert!(standing.contains(WorldPoint::new(0.0, 0.9)?));
/// assert!(!standing.contains(WorldPoint::new(0.9, 0.0)?));
/// # Ok::<(), daidalos_core::geometry::WorldError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrientedBox {
    center: WorldPoint,
    half_width: f32,
    half_height: f32,
    degrees: f32,
}

impl OrientedBox {
    /// A caixa pelo centro, meia largura, meia altura e giro em graus. As
    /// medidas chegam já válidas (finitas e positivas) de quem chama.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::{OrientedBox, WorldPoint};
    ///
    /// let square = OrientedBox::new(WorldPoint::new(2.0, 2.0)?, 1.0, 1.0, 0.0);
    /// assert!(square.contains(WorldPoint::new(3.0, 3.0)?));
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    #[must_use]
    pub const fn new(center: WorldPoint, half_width: f32, half_height: f32, degrees: f32) -> Self {
        Self {
            center,
            half_width,
            half_height,
            degrees,
        }
    }

    /// Os quatro cantos já girados, na ordem em que, sem giro, são: superior
    /// esquerdo, superior direito, inferior direito, inferior esquerdo.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::{OrientedBox, WorldPoint};
    ///
    /// let flat = OrientedBox::new(WorldPoint::new(0.0, 0.0)?, 1.0, 0.5, 0.0);
    /// assert_eq!(flat.corners()[0], WorldPoint::new(-1.0, -0.5)?);
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    #[must_use]
    pub fn corners(self) -> [WorldPoint; 4] {
        let (width, height) = (self.half_width, self.half_height);
        [
            (-width, -height),
            (width, -height),
            (width, height),
            (-width, height),
        ]
        .map(|(x, y)| self.world_corner(x, y))
    }

    /// Se o ponto cai dentro da caixa girada, borda incluída.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::{OrientedBox, WorldPoint};
    ///
    /// let diamond = OrientedBox::new(WorldPoint::new(0.0, 0.0)?, 1.0, 1.0, 45.0);
    /// assert!(!diamond.contains(WorldPoint::new(0.9, 0.9)?));
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    #[must_use]
    pub fn contains(self, point: WorldPoint) -> bool {
        let (sin, cos) = self.degrees.to_radians().sin_cos();
        let (dx, dy) = (point.x() - self.center.x(), point.y() - self.center.y());
        let (x, y) = (dx * cos + dy * sin, dy * cos - dx * sin);
        x.abs() <= self.half_width + BORDER_TOLERANCE
            && y.abs() <= self.half_height + BORDER_TOLERANCE
    }

    /// A caixa alinhada aos eixos que envolve a girada.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::{OrientedBox, WorldPoint};
    ///
    /// let flat = OrientedBox::new(WorldPoint::new(0.0, 0.0)?, 1.0, 0.5, 0.0);
    /// assert_eq!(flat.bounds().width(), 2.0);
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    #[must_use]
    pub fn bounds(self) -> WorldRect {
        let [first, rest @ ..] = self.corners();
        rest.into_iter()
            .fold(WorldRect::from_corners(first, first), |rect, corner| {
                rect.union(WorldRect::from_corners(corner, corner))
            })
    }

    /// O ponto `(x, y)` do referencial da caixa, girado e levado ao mundo. Só
    /// estoura perto de `f32::MAX`, e aí o canto fica no centro.
    fn world_corner(self, x: f32, y: f32) -> WorldPoint {
        let (sin, cos) = self.degrees.to_radians().sin_cos();
        self.center
            .offset(x * cos - y * sin, x * sin + y * cos)
            .unwrap_or(self.center)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).unwrap()
    }

    fn assert_near(got: WorldPoint, x: f32, y: f32) {
        let off = (got.x() - x).abs().max((got.y() - y).abs());
        assert!(off < 1e-4, "got {got:?}, expected ({x}, {y})");
    }

    #[test]
    fn corners_turn_from_x_towards_y_around_the_center() {
        let corners = OrientedBox::new(point(10.0, 20.0), 1.0, 0.5, 90.0).corners();
        assert_near(corners[0], 10.5, 19.0);
        assert_near(corners[1], 10.5, 21.0);
        assert_near(corners[2], 9.5, 21.0);
        assert_near(corners[3], 9.5, 19.0);
    }

    #[test]
    fn contains_follows_the_rotation_around_an_off_origin_center() {
        let standing = OrientedBox::new(point(10.0, 20.0), 1.0, 0.5, 90.0);
        assert!(standing.contains(point(10.0, 20.9)));
        assert!(!standing.contains(point(10.9, 20.0)));
    }

    #[test]
    fn contains_includes_the_rotated_border() {
        let standing = OrientedBox::new(point(0.0, 0.0), 1.0, 0.5, 90.0);
        assert!(standing.contains(point(0.5, 1.0)));
        assert!(!standing.contains(point(0.51, 1.0)));
        assert!(!standing.contains(point(0.5, 1.01)));
    }

    #[test]
    fn slanted_box_turns_clockwise_on_screen() {
        let bar = OrientedBox::new(point(0.0, 0.0), 2.0, 0.1, 45.0);
        assert!(bar.contains(point(1.0, 1.0)));
        assert!(!bar.contains(point(1.0, -1.0)));
    }

    #[test]
    fn bounds_wrap_the_rotated_corners() {
        let diamond = OrientedBox::new(point(1.0, 1.0), 1.0, 1.0, 45.0).bounds();
        let reach = std::f32::consts::SQRT_2;
        assert_near(diamond.min(), 1.0 - reach, 1.0 - reach);
        assert_near(diamond.max(), 1.0 + reach, 1.0 + reach);
    }
}
