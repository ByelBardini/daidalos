//! O texto da imagem do mestre, na Hanken Grotesk embutida. O único lugar do
//! projeto que usa o `ab_glyph`.

use ab_glyph::{Font, FontRef, OutlinedGlyph, PxScale, point};

use super::Surface;
use super::canvas::{over, whole};
use crate::document::Color;

/// TTF variável: a instância padrão dela é o peso 400, o que se desenha aqui.
const HANKEN: &[u8] = include_bytes!("../../assets/fonts/HankenGrotesk[wght].ttf");

/// A fonte do texto exportado.
pub(crate) struct Typeface {
    font: FontRef<'static>,
    units_per_em: f32,
}

/// Uma linha de texto em pixels da imagem: começa em `left` e fica centrada na
/// altura `middle`.
pub(crate) struct TextLine<'a> {
    pub(crate) text: &'a str,
    pub(crate) left: f32,
    pub(crate) middle: f32,
    /// O tamanho do em, como o `font-size` do CSS.
    pub(crate) size: f32,
    pub(crate) color: Color,
}

impl Typeface {
    #[expect(
        clippy::expect_used,
        reason = "os bytes são embutidos na compilação e os testes os leem"
    )]
    pub(crate) fn embedded() -> Self {
        let font = FontRef::try_from_slice(HANKEN).expect("the embedded font is a valid TTF");
        let units = font.units_per_em();
        let units_per_em = units.expect("the embedded font declares its units per em");
        Self { font, units_per_em }
    }

    /// O avanço de `letter` em pixels. Não há kerning, então a largura de um
    /// texto é a soma dos avanços.
    pub(crate) fn advance(&self, letter: char, size: f32) -> f32 {
        let units = self.font.h_advance_unscaled(self.font.glyph_id(letter));
        units * size / self.units_per_em
    }

    pub(crate) fn width(&self, text: &str, size: f32) -> f32 {
        text.chars().map(|letter| self.advance(letter, size)).sum()
    }

    pub(super) fn draw(&self, surface: &mut Surface<'_>, line: &TextLine<'_>) {
        let region = surface.region;
        let (top, bottom) = (line.middle - line.size, line.middle + line.size);
        if whole(bottom.ceil()) < region.y0 || whole(top.floor()) > region.y1 {
            return;
        }
        let mut left = line.left;
        for letter in line.text.chars() {
            if let Some(glyph) = self.outlined(letter, line, left) {
                blend(surface, &glyph, line.color);
            }
            left += self.advance(letter, line.size);
        }
    }

    fn outlined(&self, letter: char, line: &TextLine<'_>, left: f32) -> Option<OutlinedGlyph> {
        // O `PxScale` do ab_glyph é a altura de ascendente a descendente, não o em.
        let height = self.font.height_unscaled();
        let scale = PxScale::from(line.size * height / self.units_per_em);
        let middle_to_baseline =
            f32::midpoint(self.font.ascent_unscaled(), self.font.descent_unscaled());
        let baseline = line.middle + middle_to_baseline * line.size / self.units_per_em;
        let id = self.font.glyph_id(letter);
        let glyph = id.with_scale_and_position(scale, point(left, baseline));
        self.font.outline_glyph(glyph)
    }
}

fn blend(surface: &mut Surface<'_>, glyph: &OutlinedGlyph, color: Color) {
    let origin = glyph.px_bounds().min;
    let (x0, y0) = (whole(origin.x), whole(origin.y));
    let region = surface.region;
    let pixels = surface.pixmap.data_mut().as_chunks_mut::<4>().0;
    let ink = [color.red(), color.green(), color.blue(), u8::MAX];
    glyph.draw(|column, row, coverage| {
        let x = x0.saturating_add_unsigned(column);
        let y = y0.saturating_add_unsigned(row);
        let inside = (region.x0..region.x1).contains(&x) && (region.y0..region.y1).contains(&y);
        if inside {
            let at = region.index_of(x, y);
            pixels[at] = over(pixels[at], ink, alpha_of(coverage));
        }
    });
}

#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "o valor é preso a 0..=255 antes da conversão; NaN vira 0"
)]
fn alpha_of(coverage: f32) -> u8 {
    (coverage * 255.0).round().clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_font_has_a_glyph_for_every_portuguese_letter() {
        let face = Typeface::embedded();
        for letter in "aZçãõáéíóúâêôàÇÃÉ0123456789".chars() {
            assert_ne!(face.font.glyph_id(letter).0, 0, "{letter}");
        }
    }

    #[test]
    fn width_is_the_sum_of_the_advances_and_scales_with_the_size() {
        let face = Typeface::embedded();
        let apart = face.advance('a', 14.0) + face.advance('b', 14.0);
        assert!((face.width("ab", 14.0) - apart).abs() < 1e-4);
        assert!((face.width("ab", 28.0) - 2.0 * apart).abs() < 1e-3);
        assert!(face.width("", 14.0).abs() < 1e-6);
    }

    #[test]
    fn m_is_wider_than_i() {
        let face = Typeface::embedded();
        assert!(face.advance('m', 14.0) > 2.0 * face.advance('i', 14.0));
    }
}
