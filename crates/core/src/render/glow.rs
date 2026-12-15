//! A área que é fonte de luz: a forma engrossada até o alcance, esfumada na
//! queda, recortada pelo que ela enxerga e somada em *screen*. É o
//! `lighting_layer/glow.rs` do viewport.

use tiny_skia::{FillRule, LineJoin, Path, PathBuilder, Stroke, Transform};

use super::blur::{blur, reach};
use super::canvas::{PixelRect, Projection, scaled, whole};
use super::lighting::{LightMap, middle};
use super::mask::Coverage;
use super::path::{polyline, shape_path};
use super::pixels_of;
use crate::lighting::SceneGlow;

/// Desvio acima do qual o desfoque é feito numa máscara menor: a conta no
/// tamanho cheio cresce com o quadrado do alcance e estouraria a memória.
const MOST_DEVIATION: f32 = 16.0;

/// Soma a luz de `glow` ao mapa de luz.
pub(super) fn paint(map: &mut LightMap, glow: &SceneGlow, projection: Projection) {
    let Some(clip) = reach_path(glow, projection) else {
        return;
    };
    let Some(rect) = pixels_of(&clip).intersect(map.region()) else {
        return;
    };
    let Some(soft) = Soft::of(glow, projection, rect) else {
        return;
    };
    let clip = Coverage::of(&clip, FillRule::Winding, rect);
    let strength = u8::try_from(whole((glow.strength.get() * 255.0).round())).unwrap_or(0);
    map.screen(rect, glow.color, |x, y| {
        scaled(scaled(soft.at(x, y), clip.at(x, y)), strength)
    });
}

/// A união dos polígonos de visibilidade, num caminho só.
fn reach_path(glow: &SceneGlow, projection: Projection) -> Option<Path> {
    let mut path = PathBuilder::new();
    for polygon in &glow.reach {
        polyline(&mut path, polygon, projection);
        path.close();
    }
    path.finish()
}

/// A forma acesa já desfocada, numa grade `factor` vezes menor presa à origem
/// da imagem.
struct Soft {
    factor: i32,
    wide: PixelRect,
    alpha: Vec<u8>,
}

impl Soft {
    /// Cheia até `radius × (1 − softness)` e zero em `radius`: o traço vai até
    /// o meio da queda e o desfoque cobre o resto.
    fn of(glow: &SceneGlow, projection: Projection, rect: PixelRect) -> Option<Self> {
        let (radius, softness) = (glow.radius.get(), glow.softness.get());
        let deviation = radius * softness / 4.0 * projection.zoom();
        let factor = whole((deviation / MOST_DEVIATION).ceil()).max(1);
        let shrink = 1.0 / to_pixels(factor);
        let width = 2.0 * radius * (1.0 - softness / 2.0) * projection.zoom();
        let wide = reduced(rect, factor).grown(reach(deviation * shrink));
        let mut alpha = thickened(shape_path(&glow.geometry, projection)?, width, shrink, wide);
        blur(&mut alpha, wide.width(), deviation * shrink);
        Some(Self {
            factor,
            wide,
            alpha,
        })
    }

    /// Interpola entre os quatro pontos da grade em volta do pixel.
    fn at(&self, x: i32, y: i32) -> u8 {
        let (column, right) = self.between(x);
        let (row, down) = self.between(y);
        let value = |dx: i32, dy: i32| {
            let at = self.wide.index_of(column + dx, row + dy);
            f32::from(self.alpha[at])
        };
        let top = value(0, 0) * (1.0 - right) + value(1, 0) * right;
        let bottom = value(0, 1) * (1.0 - right) + value(1, 1) * right;
        let mixed = top * (1.0 - down) + bottom * down;
        u8::try_from(whole(mixed.round())).unwrap_or(u8::MAX)
    }

    /// O ponto da grade antes de `pixel` e quanto falta dele para o seguinte.
    fn between(&self, pixel: i32) -> (i32, f32) {
        let at = middle(pixel) / to_pixels(self.factor) - 0.5;
        (whole(at.floor()), at - at.floor())
    }
}

/// A cobertura de `shape` com o traço de `width` pixels em volta, na grade
/// reduzida por `shrink`: os dois na mesma cor opaca, um "sobre" do outro.
fn thickened(shape: Path, width: f32, shrink: f32, rect: PixelRect) -> Vec<u8> {
    let covered = |path: Option<Path>| {
        let small = path.and_then(|path| path.transform(Transform::from_scale(shrink, shrink)));
        small.map_or_else(
            || Coverage::empty(rect),
            |path| Coverage::of(&path, FillRule::Winding, rect),
        )
    };
    let stroke = covered(shape.stroke(&round_pen(width), shrink));
    let fill = covered(Some(shape));
    let over = |(x, y)| {
        let below = fill.at(x, y);
        below.saturating_add(scaled(stroke.at(x, y), 255 - below))
    };
    rect.pixels().map(over).collect()
}

/// Os pontos da grade que a interpolação de `rect` lê.
fn reduced(rect: PixelRect, factor: i32) -> PixelRect {
    PixelRect {
        x0: rect.x0.div_euclid(factor) - 1,
        y0: rect.y0.div_euclid(factor) - 1,
        x1: rect.x1.div_euclid(factor) + 2,
        y1: rect.y1.div_euclid(factor) + 2,
    }
}

fn round_pen(width: f32) -> Stroke {
    Stroke {
        width,
        line_join: LineJoin::Round,
        ..Stroke::default()
    }
}

#[expect(
    clippy::as_conversions,
    clippy::cast_precision_loss,
    reason = "fator pequeno, exato no f32"
)]
fn to_pixels(factor: i32) -> f32 {
    factor as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{LightRadius, LightSoftness, LightSource, Opacity};
    use crate::geometry::{PixelsPerCell, ShapeGeometry, WorldPoint, WorldRect};

    fn point(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).unwrap()
    }

    fn square_glow(radius: f32, softness: f32) -> SceneGlow {
        let corners = WorldRect::from_corners(point(0.0, 0.0), point(2.0, 2.0));
        SceneGlow {
            geometry: ShapeGeometry::rect(corners).unwrap(),
            color: LightSource::DEFAULT.color,
            radius: LightRadius::new(radius).unwrap(),
            softness: LightSoftness::new(softness).unwrap(),
            strength: Opacity::new(1.0).unwrap(),
            reach: Vec::new(),
        }
    }

    /// A máscara de um brilho de raio 4 em volta do quadrado de 2 × 2, no
    /// pixel `at` da linha do meio.
    fn at_column(pixels_per_cell: f32, at: i32) -> u8 {
        let projection = Projection {
            corner: point(0.0, 0.0),
            pixels_per_cell: PixelsPerCell::new(pixels_per_cell).unwrap(),
        };
        let middle_row = whole(pixels_per_cell);
        let rect = PixelRect {
            x0: at,
            y0: middle_row,
            x1: at + 1,
            y1: middle_row + 1,
        };
        let glow = square_glow(4.0, 1.0);
        Soft::of(&glow, projection, rect)
            .unwrap()
            .at(at, middle_row)
    }

    /// Aos `cells` do contorno direito.
    fn along(pixels_per_cell: f32, cells: f32) -> u8 {
        at_column(pixels_per_cell, whole((2.0 + cells) * pixels_per_cell))
    }

    #[test]
    fn the_mask_is_the_same_to_both_sides_of_the_shape() {
        // Sem redução (10 px) e com a grade 7× (100 px).
        for (pixels_per_cell, side) in [(10.0, 20), (100.0, 200)] {
            for away in [side, side * 2, side * 3 / 2] {
                let right = at_column(pixels_per_cell, side + away);
                let left = at_column(pixels_per_cell, -1 - away);
                assert!(right.abs_diff(left) <= 2, "{away}: {left} {right}");
            }
        }
    }

    #[test]
    fn the_smaller_mask_of_a_wide_blur_matches_the_full_one() {
        // 10 px por célula: desvio 10, sem redução. 100: desvio 100, grade 7×.
        for cells in [0.5, 1.0, 2.0, 3.0] {
            let (full, reduced) = (along(10.0, cells), along(100.0, cells));
            assert!(full.abs_diff(reduced) <= 12, "{cells}: {full} {reduced}");
        }
    }

    #[test]
    fn the_light_ends_at_the_radius() {
        assert!(along(100.0, 0.5) > 200);
        assert!(along(100.0, 4.2) < 8);
    }
}
