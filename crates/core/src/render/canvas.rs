//! Retângulos em pixels da imagem final, a passagem de mundo para pixel e a
//! composição de um pixel sobre o outro.

use crate::geometry::{PixelsPerCell, WorldPoint, WorldRect};

/// Folga que mantém a conta dos retângulos longe do limite do `i32`.
const PIXEL_LIMIT: f32 = 1_000_000_000.0;

/// Retângulo de pixels da imagem final: `x0..x1` e `y0..y1`. Pode sair dela.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PixelRect {
    pub(super) x0: i32,
    pub(super) y0: i32,
    pub(super) x1: i32,
    pub(super) y1: i32,
}

impl PixelRect {
    pub(super) fn width(self) -> usize {
        usize::try_from(self.x1.saturating_sub(self.x0)).unwrap_or(0)
    }

    pub(super) fn height(self) -> usize {
        usize::try_from(self.y1.saturating_sub(self.y0)).unwrap_or(0)
    }

    pub(super) fn area(self) -> usize {
        self.width() * self.height()
    }

    /// `None` quando os dois não têm pixel em comum.
    pub(super) fn intersect(self, other: Self) -> Option<Self> {
        let both = Self {
            x0: self.x0.max(other.x0),
            y0: self.y0.max(other.y0),
            x1: self.x1.min(other.x1),
            y1: self.y1.min(other.y1),
        };
        (both.x0 < both.x1 && both.y0 < both.y1).then_some(both)
    }

    pub(super) fn grown(self, margin: i32) -> Self {
        Self {
            x0: self.x0.saturating_sub(margin),
            y0: self.y0.saturating_sub(margin),
            x1: self.x1.saturating_add(margin),
            y1: self.y1.saturating_add(margin),
        }
    }

    /// Posição do pixel `(x, y)` da imagem num buffer deste retângulo; `(x, y)`
    /// tem de estar dentro dele.
    pub(super) fn index_of(self, x: i32, y: i32) -> usize {
        let column = usize::try_from(x.saturating_sub(self.x0)).unwrap_or(0);
        let row = usize::try_from(y.saturating_sub(self.y0)).unwrap_or(0);
        row * self.width() + column
    }

    /// Os pixels, linha a linha.
    pub(super) fn pixels(self) -> impl Iterator<Item = (i32, i32)> {
        (self.y0..self.y1).flat_map(move |y| (self.x0..self.x1).map(move |x| (x, y)))
    }
}

/// Onde o mundo cai na imagem: o canto da área e os pixels por célula.
#[derive(Debug, Clone, Copy)]
pub(super) struct Projection {
    pub(super) corner: WorldPoint,
    pub(super) pixels_per_cell: PixelsPerCell,
}

impl Projection {
    pub(super) fn zoom(self) -> f32 {
        self.pixels_per_cell.get()
    }

    pub(super) fn point(self, at: WorldPoint) -> (f32, f32) {
        let x = (at.x() - self.corner.x()) * self.zoom();
        let y = (at.y() - self.corner.y()) * self.zoom();
        (x, y)
    }

    /// Os pixels que a caixa do mundo toca.
    pub(super) fn rect(self, bounds: WorldRect) -> PixelRect {
        let (left, top) = self.point(bounds.min());
        let (right, bottom) = self.point(bounds.max());
        PixelRect {
            x0: whole(left.floor()),
            y0: whole(top.floor()),
            x1: whole(right.ceil()),
            y1: whole(bottom.ceil()),
        }
    }
}

/// Float já arredondado → pixel, preso à folga.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "o valor é preso a uma faixa que o i32 representa; NaN vira 0"
)]
pub(super) fn whole(value: f32) -> i32 {
    value.clamp(-PIXEL_LIMIT, PIXEL_LIMIT) as i32
}

/// `value × factor / 255`, arredondado.
pub(super) fn scaled(value: u8, factor: u8) -> u8 {
    let product = (u32::from(value) * u32::from(factor) + 127) / 255;
    u8::try_from(product).unwrap_or(u8::MAX)
}

/// `top` sobre `bottom`, os dois com o alfa pré-multiplicado; `coverage` é o
/// quanto do pixel o `top` ocupa.
pub(super) fn over(bottom: [u8; 4], top: [u8; 4], coverage: u8) -> [u8; 4] {
    let source = top.map(|channel| scaled(channel, coverage));
    let remaining = 255 - source[3];
    std::array::from_fn(|at| source[at].saturating_add(scaled(bottom[at], remaining)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_coverage_of_an_opaque_color_replaces_what_is_below() {
        let red = [200, 0, 0, 255];
        assert_eq!(over([1, 2, 3, 255], red, 255), red);
        assert_eq!(over([1, 2, 3, 255], red, 0), [1, 2, 3, 255]);
    }

    #[test]
    fn half_coverage_mixes_the_two_in_the_middle() {
        let mixed = over([0, 0, 0, 255], [200, 100, 0, 255], 128);
        assert_eq!(mixed, [100, 50, 0, 255]);
    }

    #[test]
    fn projection_counts_pixels_from_the_corner_of_the_area() {
        let corner = WorldPoint::new(-2.0, 1.0).unwrap();
        let projection = Projection {
            corner,
            pixels_per_cell: PixelsPerCell::DEFAULT,
        };
        let at = WorldPoint::new(0.0, 1.5).unwrap();
        assert_eq!(projection.point(at), (140.0, 35.0));
    }

    #[test]
    fn rects_without_common_pixels_do_not_intersect() {
        let left = PixelRect {
            x0: 0,
            y0: 0,
            x1: 10,
            y1: 10,
        };
        let right = PixelRect {
            x0: 10,
            y0: 0,
            x1: 20,
            y1: 10,
        };
        assert_eq!(left.intersect(right), None);
        assert_eq!(
            left.grown(1).intersect(right).map(PixelRect::area),
            Some(10)
        );
    }
}
