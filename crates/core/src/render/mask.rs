//! Cobertura (alfa) de um caminho num retângulo de pixels.
//!
//! O `tiny-skia` recorta o caminho na borda do buffer, e o recorte muda o
//! anti-serrilhado em frações. Por isso a conta é sempre feita em blocos fixos
//! da imagem: o mesmo pixel sai igual em qualquer ladrilho.

use tiny_skia::{FillRule, Mask, Path, Transform};

use super::blur::{blur, reach};
use super::canvas::{PixelRect, scaled};

/// Lado do bloco fixo, em pixels.
const BLOCK: i32 = 256;
const BLOCK_SIDE: u32 = 256;

/// Quanto de cada pixel de `rect` está coberto, de 0 a 255.
pub(super) struct Coverage {
    rect: PixelRect,
    alpha: Vec<u8>,
}

impl Coverage {
    pub(super) fn empty(rect: PixelRect) -> Self {
        Self {
            rect,
            alpha: vec![0; rect.area()],
        }
    }

    /// Preenche `path`, com as coordenadas em pixels da imagem.
    pub(super) fn of(path: &Path, rule: FillRule, rect: PixelRect) -> Self {
        let mut coverage = Self::empty(rect);
        let Some(mut block) = Mask::new(BLOCK_SIDE, BLOCK_SIDE) else {
            return coverage;
        };
        for (left, top) in blocks(rect) {
            block.clear();
            let shift = Transform::from_translate(-offset(left), -offset(top));
            block.fill_path(path, rule, true, shift);
            coverage.copy_block(&block, left, top);
        }
        coverage
    }

    /// Como [`Coverage::of`], borrada; a conta usa também a vizinhança de
    /// `rect` que o desfoque alcança.
    pub(super) fn blurred(path: &Path, rect: PixelRect, deviation: f32) -> Self {
        let wide = rect.grown(reach(deviation));
        let mut coverage = Self::of(path, FillRule::Winding, wide);
        blur(&mut coverage.alpha, wide.width(), deviation);
        coverage.cropped(rect)
    }

    pub(super) fn at(&self, x: i32, y: i32) -> u8 {
        self.alpha[self.rect.index_of(x, y)]
    }

    fn copy_block(&mut self, block: &Mask, left: i32, top: i32) {
        let area = PixelRect {
            x0: left,
            y0: top,
            x1: left.saturating_add(BLOCK),
            y1: top.saturating_add(BLOCK),
        };
        let Some(shared) = self.rect.intersect(area) else {
            return;
        };
        for y in shared.y0..shared.y1 {
            let from = area.index_of(shared.x0, y);
            let to = self.rect.index_of(shared.x0, y);
            let row = &block.data()[from..from + shared.width()];
            self.alpha[to..to + shared.width()].copy_from_slice(row);
        }
    }

    fn cropped(&self, rect: PixelRect) -> Self {
        let alpha = rect.pixels().map(|(x, y)| self.at(x, y)).collect();
        Self { rect, alpha }
    }

    /// Tira `cut` da cobertura: o recorte da borracha.
    pub(super) fn cut(&mut self, cut: &Self) {
        for ((x, y), alpha) in self.rect.pixels().zip(&mut self.alpha) {
            *alpha = scaled(*alpha, 255 - cut.at(x, y));
        }
    }

    /// Cobertura total, para o item sem silhueta própria.
    pub(super) fn full(rect: PixelRect) -> Self {
        Self {
            rect,
            alpha: vec![255; rect.area()],
        }
    }
}

/// O canto dos blocos fixos que tocam `rect`.
fn blocks(rect: PixelRect) -> impl Iterator<Item = (i32, i32)> {
    let along = |from: i32, to: i32| {
        let first = from.div_euclid(BLOCK);
        let last = to.saturating_sub(1).div_euclid(BLOCK);
        (first..=last).map(|index| index.saturating_mul(BLOCK))
    };
    along(rect.y0, rect.y1)
        .flat_map(move |top| along(rect.x0, rect.x1).map(move |left| (left, top)))
}

/// Canto de bloco → deslocamento do caminho. Cabe exato num `f32`.
#[expect(
    clippy::as_conversions,
    clippy::cast_precision_loss,
    reason = "múltiplo de 256 bem abaixo de 2^31: exato no f32"
)]
fn offset(pixel: i32) -> f32 {
    pixel as f32
}

#[cfg(test)]
mod tests {
    use tiny_skia::PathBuilder;

    use super::*;

    fn rect(x0: i32, y0: i32, x1: i32, y1: i32) -> PixelRect {
        PixelRect { x0, y0, x1, y1 }
    }

    fn circle() -> Path {
        let mut path = PathBuilder::new();
        path.push_circle(256.0, 256.0, 100.3);
        path.finish().unwrap()
    }

    #[test]
    fn same_pixel_has_the_same_coverage_in_any_rect() {
        let whole = Coverage::of(&circle(), FillRule::Winding, rect(100, 100, 400, 400));
        let part = Coverage::of(&circle(), FillRule::Winding, rect(317, 303, 350, 340));
        for (x, y) in rect(317, 303, 350, 340).pixels() {
            assert_eq!(part.at(x, y), whole.at(x, y), "({x}, {y})");
        }
        assert_eq!(whole.at(256, 256), 255);
        assert_eq!(whole.at(101, 101), 0);
    }

    #[test]
    fn cut_removes_what_the_other_covers() {
        let area = rect(240, 240, 272, 272);
        let mut kept = Coverage::full(area);
        kept.cut(&Coverage::of(&circle(), FillRule::Winding, area));
        assert_eq!(kept.at(256, 256), 0);
    }
}
