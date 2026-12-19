//! O espelho em volta de um eixo que passa por um pivô.

use super::{AffineMap, ShapeError, ShapeGeometry};
use crate::geometry::WorldPoint;

/// Em que sentido o espelho vira: os mesmos nomes dos botões do editor.
///
/// # Examples
///
/// ```
/// use daidalos_core::geometry::{MirrorAxis, ShapeGeometry, WorldPoint};
///
/// let well = ShapeGeometry::ellipse(WorldPoint::new(1.0, 1.0)?, 1.0, 1.0)?;
/// let flipped = well.mirrored(MirrorAxis::Horizontal, WorldPoint::new(3.0, 0.0)?)?;
/// assert_eq!(flipped.bounds().min(), WorldPoint::new(4.0, 0.0)?);
/// # Ok::<(), daidalos_core::geometry::ShapeError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MirrorAxis {
    /// Troca esquerda e direita: `x` vira em volta do `x` do pivô.
    Horizontal,
    /// Troca cima e baixo: `y` vira em volta do `y` do pivô.
    Vertical,
}

impl AffineMap {
    /// O mapa que espelha em volta do pivô (escala −1 num eixo só).
    pub(crate) fn mirroring(axis: MirrorAxis, pivot: WorldPoint) -> Self {
        let (scale_x, scale_y) = match axis {
            MirrorAxis::Horizontal => (-1.0, 1.0),
            MirrorAxis::Vertical => (1.0, -1.0),
        };
        Self {
            from_origin: pivot,
            to_origin: pivot,
            scale_x,
            scale_y,
        }
    }
}

impl ShapeGeometry {
    /// A forma refletida: `pivot` é um ponto do eixo do espelho.
    ///
    /// # Errors
    ///
    /// [`ShapeError::World`] quando algum ponto sairia do alcance de `f32`; o
    /// erro do construtor quando o arredondamento achataria a forma.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::{MirrorAxis, ShapeGeometry, WorldPoint};
    ///
    /// let well = ShapeGeometry::ellipse(WorldPoint::new(1.0, 1.0)?, 1.0, 1.0)?;
    /// let flipped = well.mirrored(MirrorAxis::Vertical, WorldPoint::new(0.0, 3.0)?)?;
    /// assert_eq!(flipped.bounds().max(), WorldPoint::new(2.0, 6.0)?);
    /// # Ok::<(), daidalos_core::geometry::ShapeError>(())
    /// ```
    pub fn mirrored(&self, axis: MirrorAxis, pivot: WorldPoint) -> Result<Self, ShapeError> {
        self.mapped(&AffineMap::mirroring(axis, pivot))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{ShapeView, WorldRect};

    fn point(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).unwrap()
    }

    fn rect(min: (f32, f32), max: (f32, f32)) -> ShapeGeometry {
        let bounds = WorldRect::from_corners(point(min.0, min.1), point(max.0, max.1));
        ShapeGeometry::rect(bounds).unwrap()
    }

    fn triangle() -> ShapeGeometry {
        let points = vec![point(0.0, 0.0), point(2.0, 0.0), point(2.0, 1.0)];
        ShapeGeometry::polygon(points).unwrap()
    }

    #[test]
    fn rect_mirrored_horizontally_swaps_sides_around_the_pivot_x() {
        let found = rect((1.0, 1.0), (3.0, 2.0)).mirrored(MirrorAxis::Horizontal, point(5.0, 9.0));
        assert_eq!(found.unwrap(), rect((7.0, 1.0), (9.0, 2.0)));
    }

    #[test]
    fn rect_mirrored_vertically_swaps_top_and_bottom_around_the_pivot_y() {
        let found = rect((1.0, 1.0), (3.0, 2.0)).mirrored(MirrorAxis::Vertical, point(9.0, 4.0));
        assert_eq!(found.unwrap(), rect((1.0, 6.0), (3.0, 7.0)));
    }

    #[test]
    fn ellipse_mirrored_moves_the_center_and_keeps_positive_radii() {
        let well = ShapeGeometry::ellipse(point(1.0, 1.0), 2.0, 0.5).unwrap();
        let found = well
            .mirrored(MirrorAxis::Horizontal, point(3.0, 0.0))
            .unwrap();
        let ShapeView::Ellipse { center, rx, ry } = found.view() else {
            unreachable!("an ellipse mirrors into an ellipse")
        };
        assert_eq!((center, rx, ry), (point(5.0, 1.0), 2.0, 0.5));
    }

    #[test]
    fn polygon_mirrored_reflects_every_point_in_order() {
        let found = triangle().mirrored(MirrorAxis::Horizontal, point(2.0, 0.0));
        let expected = [point(4.0, 0.0), point(2.0, 0.0), point(2.0, 1.0)];
        assert_eq!(found.unwrap().view(), ShapeView::Polygon(&expected));
    }

    #[test]
    fn mirrored_twice_on_the_same_pivot_is_the_original_shape() {
        let pivot = point(3.5, -1.25);
        for axis in [MirrorAxis::Horizontal, MirrorAxis::Vertical] {
            let once = triangle().mirrored(axis, pivot).unwrap();
            assert_ne!(once, triangle(), "{axis:?}");
            assert_eq!(once.mirrored(axis, pivot).unwrap(), triangle(), "{axis:?}");
        }
    }
}
