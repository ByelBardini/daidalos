//! A prancheta dos sprites: desenha em 4x e reduz no fim, para o contorno sair
//! suave. As medidas são em px da imagem final, e a conta é toda em inteiros
//! para duas execuções darem os mesmos bytes.

use image::{Rgba, RgbaImage};

pub(super) const WIDTH: u32 = 280;
pub(super) const HEIGHT: u32 = 160;
const SCALE: u32 = 4;
const SHADOW: Rgba<u8> = Rgba([0, 0, 0, 70]);
const SHADOW_DROP: u32 = 5 * SCALE;

/// Uma cor opaca.
pub(super) const fn solid(red: u8, green: u8, blue: u8) -> Rgba<u8> {
    Rgba([red, green, blue, 255])
}

/// Um retângulo em px: cobre de `left`/`top` até antes de `right`/`bottom`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Area {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

pub(super) const fn area(left: u32, top: u32, right: u32, bottom: u32) -> Area {
    Area {
        left,
        top,
        right,
        bottom,
    }
}

impl Area {
    /// O retângulo `by` px para dentro em cada lado.
    pub(super) const fn inset(self, by: u32) -> Self {
        area(
            self.left + by,
            self.top + by,
            self.right - by,
            self.bottom - by,
        )
    }
}

pub(super) struct Canvas(RgbaImage);

impl Canvas {
    pub(super) fn new() -> Self {
        Self(RgbaImage::new(WIDTH * SCALE, HEIGHT * SCALE))
    }

    /// Pinta a área; `color_at` recebe o ponto na escala da prancheta e `None`
    /// deixa o que havia.
    fn paint(&mut self, area: Area, color_at: impl Fn(u32, u32) -> Option<Rgba<u8>>) {
        for y in area.top * SCALE..area.bottom * SCALE {
            for x in area.left * SCALE..area.right * SCALE {
                self.dab((x, y), color_at(x, y));
            }
        }
    }

    fn dab(&mut self, (x, y): (u32, u32), color: Option<Rgba<u8>>) {
        if let Some(color) = color {
            over(self.0.get_pixel_mut(x, y), color);
        }
    }

    pub(super) fn fill(&mut self, area: Area, color: Rgba<u8>) {
        self.paint(area, |_, _| Some(color));
    }

    /// Retângulo com contorno de `border` px.
    pub(super) fn framed(&mut self, area: Area, border: u32, colors: (Rgba<u8>, Rgba<u8>)) {
        let (edge, inner) = colors;
        self.fill(area, edge);
        self.fill(area.inset(border), inner);
    }

    /// Veio de madeira: riscos ao longo da folha, clareando e escurecendo o que
    /// já está pintado. Longos em x, porque o meio da folha estica.
    pub(super) fn grain(&mut self, area: Area) {
        for y in area.top * SCALE..area.bottom * SCALE {
            for x in area.left * SCALE..area.right * SCALE {
                lighten(self.0.get_pixel_mut(x, y), streak(x, y));
            }
        }
    }

    /// Disco de raio `radius` centrado em `center`.
    pub(super) fn disc(&mut self, center: (u32, u32), radius: u32, color: Rgba<u8>) {
        let (cx, cy) = center;
        let bounds = area(cx - radius, cy - radius, cx + radius, cy + radius);
        let doubled = |value: u32| i64::from(value) * i64::from(2 * SCALE);
        let reach = doubled(radius) * doubled(radius);
        self.paint(bounds, |x, y| {
            let dx = i64::from(2 * x + 1) - doubled(cx);
            let dy = i64::from(2 * y + 1) - doubled(cy);
            (dx * dx + dy * dy <= reach).then_some(color)
        });
    }

    /// Sombra leve abaixo de tudo que é opaco; só ocupa o que está vazio.
    fn cast_shadow(&mut self) {
        let source = self.0.clone();
        for (x, y, pixel) in self.0.enumerate_pixels_mut() {
            let above = y.checked_sub(SHADOW_DROP);
            let casts = above.is_some_and(|above| source.get_pixel(x, above).0[3] == 255);
            if casts && pixel.0[3] == 0 {
                *pixel = SHADOW;
            }
        }
    }

    /// A imagem final, com a sombra.
    pub(super) fn finish(mut self) -> RgbaImage {
        self.cast_shadow();
        RgbaImage::from_fn(WIDTH, HEIGHT, |x, y| self.averaged(x, y))
    }

    /// Média do bloco, pesada pelo alfa: o transparente não escurece a borda.
    fn averaged(&self, x: u32, y: u32) -> Rgba<u8> {
        let mut sums = [0_u32; 4];
        for dy in 0..SCALE {
            for dx in 0..SCALE {
                accumulate(&mut sums, *self.0.get_pixel(x * SCALE + dx, y * SCALE + dy));
            }
        }
        let [red, green, blue, alpha] = sums;
        if alpha == 0 {
            return Rgba([0, 0, 0, 0]);
        }
        let channel = |sum: u32| byte((sum + alpha / 2) / alpha);
        let samples = SCALE * SCALE;
        let mean_alpha = byte((alpha + samples / 2) / samples);
        Rgba([channel(red), channel(green), channel(blue), mean_alpha])
    }
}

/// Soma as cores, pesadas pelo alfa, e o próprio alfa na última posição.
fn accumulate(sums: &mut [u32; 4], Rgba(pixel): Rgba<u8>) {
    let alpha = u32::from(pixel[3]);
    for (sum, channel) in sums.iter_mut().zip(&pixel[..3]) {
        *sum += u32::from(*channel) * alpha;
    }
    sums[3] += alpha;
}

fn lighten(pixel: &mut Rgba<u8>, shift: i8) {
    for channel in &mut pixel.0[..3] {
        *channel = channel.saturating_add_signed(shift);
    }
}

fn byte(value: u32) -> u8 {
    u8::try_from(value).unwrap_or(u8::MAX)
}

/// Compõe `top` sobre o pixel. Só há cor translúcida sobre pixel opaco ou
/// vazio, então o alfa de baixo decide qual dos dois casos é.
fn over(under: &mut Rgba<u8>, top: Rgba<u8>) {
    if top.0[3] == 255 || under.0[3] == 0 {
        *under = top;
        return;
    }
    let weight = u32::from(top.0[3]);
    for (below, above) in under.0[..3].iter_mut().zip(&top.0[..3]) {
        let mixed = u32::from(*above) * weight + u32::from(*below) * (255 - weight);
        *below = byte((mixed + 127) / 255);
    }
}

/// Clareamento do veio num ponto: o mesmo ponto dá sempre o mesmo valor.
fn streak(x: u32, y: u32) -> i8 {
    let row = y / (2 * SCALE);
    let run = (x + row.wrapping_mul(97)) / (56 * SCALE);
    let mut hash = run.wrapping_mul(374_761_393) ^ row.wrapping_mul(668_265_263);
    hash = (hash ^ (hash >> 13)).wrapping_mul(1_274_126_177);
    let step = i8::try_from((hash >> 16) % 5).unwrap_or(0);
    (step - 2) * 5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filled_area_is_opaque_inside_and_empty_outside() {
        let mut canvas = Canvas::new();
        canvas.fill(area(10, 10, 20, 20), solid(200, 100, 50));
        let art = canvas.finish();
        assert_eq!(*art.get_pixel(15, 15), solid(200, 100, 50));
        assert_eq!(art.get_pixel(30, 15).0[3], 0);
    }

    #[test]
    fn opaque_area_casts_a_translucent_shadow_below() {
        let mut canvas = Canvas::new();
        canvas.fill(area(10, 10, 20, 20), solid(200, 100, 50));
        let art = canvas.finish();
        assert_eq!(*art.get_pixel(15, 22), SHADOW);
        assert_eq!(art.get_pixel(15, 8).0[3], 0);
    }

    #[test]
    fn translucent_color_over_an_opaque_one_stays_opaque() {
        let mut under = solid(0, 0, 0);
        over(&mut under, Rgba([255, 255, 255, 51]));
        assert_eq!(under, solid(51, 51, 51));
    }

    #[test]
    fn disc_covers_its_center_and_not_the_corner_of_its_box() {
        let mut canvas = Canvas::new();
        canvas.disc((50, 50), 10, solid(1, 2, 3));
        let art = canvas.finish();
        assert_eq!(*art.get_pixel(50, 50), solid(1, 2, 3));
        assert_eq!(art.get_pixel(41, 41).0[3], 0);
    }

    #[test]
    fn grain_changes_the_shade_and_keeps_the_alpha() {
        let mut canvas = Canvas::new();
        canvas.fill(area(0, 40, 280, 120), solid(100, 100, 100));
        canvas.grain(area(0, 40, 280, 120));
        let art = canvas.finish();
        let shades: std::collections::HashSet<u8> =
            (40..115).map(|y| art.get_pixel(9, y).0[0]).collect();
        assert!(shades.len() > 1);
        assert_eq!(art.get_pixel(9, 80).0[3], 255);
    }
}
