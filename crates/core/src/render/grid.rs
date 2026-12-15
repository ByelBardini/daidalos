//! O grid do mapa, por cima de tudo: uma linha por borda de célula da área, num
//! caminho só, para o cruzamento não somar a opacidade. O pontilhado conta a
//! partir do canto da área, então não quebra entre ladrilhos.

use tiny_skia::{Path, PathBuilder, Rect};

use super::Surface;
use super::canvas::{PixelRect, scaled, whole};
use super::paint::{Ink, fixed};
use crate::document::{ExportArea, GridLineStyle, GridSettings};

/// Espessura mínima da linha: a mesma da tela.
const MIN_GRID_PX: f32 = 0.5;

/// O vão do pontilhado é de duas linhas: o passo, de três.
const DOT_PERIOD: f32 = 3.0;

/// As linhas de um eixo: o ponto de cada uma na travessia, o comprimento delas e
/// o trecho do ladrilho nos dois sentidos.
struct Axis {
    cells: u32,
    length: f32,
    across: (i32, i32),
    along: (i32, i32),
}

pub(super) fn draw(surface: &mut Surface<'_>, area: ExportArea, grid: GridSettings) {
    let zoom = surface.projection.zoom();
    let width = (grid.thickness.get() * zoom).max(MIN_GRID_PX);
    if let Some(path) = lines_of(surface, area, width, grid.style) {
        surface.fill(&path, &ink_of(grid));
    }
}

/// Os traços das duas direções que tocam o ladrilho, num caminho só.
fn lines_of(
    surface: &Surface<'_>,
    area: ExportArea,
    width: f32,
    style: GridLineStyle,
) -> Option<Path> {
    let zoom = surface.projection.zoom();
    let [vertical, horizontal] = axes(surface.region.grown(1), area, zoom);
    let mut path = PathBuilder::new();
    let mut push = |left, top, right, bottom| {
        if let Some(rect) = Rect::from_ltrb(left, top, right, bottom) {
            path.push_rect(rect);
        }
    };
    for (low, high, from, to) in vertical.strokes(zoom, width, style) {
        push(low, from, high, to);
    }
    for (low, high, from, to) in horizontal.strokes(zoom, width, style) {
        push(from, low, to, high);
    }
    path.finish()
}

/// As linhas verticais e as horizontais.
fn axes(region: PixelRect, area: ExportArea, zoom: f32) -> [Axis; 2] {
    let side = |cells: u32| u16::try_from(cells).map_or(0.0, f32::from) * zoom;
    let vertical = Axis {
        cells: area.columns(),
        length: side(area.rows()),
        across: (region.x0, region.x1),
        along: (region.y0, region.y1),
    };
    let horizontal = Axis {
        cells: area.rows(),
        length: side(area.columns()),
        across: (region.y0, region.y1),
        along: (region.x0, region.x1),
    };
    [vertical, horizontal]
}

impl Axis {
    /// Cada traço que toca o ladrilho: as duas bordas na travessia e o começo e
    /// o fim no comprimento.
    fn strokes(
        &self,
        zoom: f32,
        width: f32,
        style: GridLineStyle,
    ) -> impl Iterator<Item = (f32, f32, f32, f32)> {
        let lines = (0..=self.cells).filter_map(move |cell| {
            let centre = u16::try_from(cell).map_or(0.0, f32::from) * zoom;
            let (low, high) = (centre - width / 2.0, centre + width / 2.0);
            let seen = whole(high.ceil()) >= self.across.0 && whole(low.floor()) <= self.across.1;
            seen.then_some((low, high))
        });
        let dashes = self.dashes(width, style);
        lines.flat_map(move |(low, high)| {
            let along = dashes.clone().into_iter();
            along.map(move |(from, to)| (low, high, from, to))
        })
    }

    /// Os trechos pintados de uma linha, os mesmos em todas as do eixo.
    fn dashes(&self, width: f32, style: GridLineStyle) -> Vec<(f32, f32)> {
        if style == GridLineStyle::Line {
            return vec![(0.0, self.length)];
        }
        let period = width * DOT_PERIOD;
        let first = whole((offset(self.along.0) / period).floor()).max(0);
        let end = offset(self.along.1).min(self.length);
        (first..i32::MAX)
            .map(|index| offset(index) * period)
            .take_while(|&from| from < end)
            .map(|from| (from, (from + width).min(self.length)))
            .collect()
    }
}

/// Pixel ou índice de traço → `f32`.
#[expect(
    clippy::as_conversions,
    clippy::cast_precision_loss,
    reason = "bem abaixo de 2^24: exato no f32"
)]
fn offset(value: i32) -> f32 {
    value as f32
}

/// A cor do grid com a opacidade dele, pré-multiplicada.
fn ink_of(grid: GridSettings) -> Ink {
    let alpha = u8::try_from(fixed(f64::from(grid.opacity.get()) * 255.0 + 0.5)).unwrap_or(u8::MAX);
    let color = grid.color;
    let channel = |value| scaled(value, alpha);
    Ink::Solid([
        channel(color.red()),
        channel(color.green()),
        channel(color.blue()),
        alpha,
    ])
}

#[cfg(test)]
mod tests {
    use crate::document::{
        Color, GridLineStyle, GridSettings, GridThickness, LayerId, MAP_BACKGROUND_DEFAULT,
        MapDocument, Opacity,
    };
    use crate::render::TileRect;
    use crate::render::tests::{RED, Scene, assert_same_pixels, filled, opaque, pixel, rect};

    const BLACK: [u8; 4] = [0, 0, 0, 255];

    fn settings(thickness: f32, opacity: f32, style: GridLineStyle) -> GridSettings {
        GridSettings {
            color: Color::rgb(0, 0, 0),
            opacity: Opacity::new(opacity).unwrap(),
            thickness: GridThickness::new(thickness).unwrap(),
            style,
            visible: true,
        }
    }

    fn scene_with(grid: GridSettings) -> Scene {
        let mut scene = Scene::of(vec![]);
        let mut json = serde_json::to_value(&scene.map).unwrap();
        json["grid"] = serde_json::to_value(grid).unwrap();
        scene.map = serde_json::from_value::<MapDocument>(json).unwrap();
        scene.grid = true;
        scene
    }

    fn background() -> [u8; 4] {
        opaque(MAP_BACKGROUND_DEFAULT)
    }

    #[test]
    fn grid_off_leaves_no_pixel() {
        let mut scene = scene_with(settings(0.1, 1.0, GridLineStyle::Line));
        scene.grid = false;
        let tile = scene.whole();
        assert!(tile.rgba().chunks(4).all(|found| found == background()));
    }

    #[test]
    fn lines_are_centred_on_the_cell_borders() {
        let tile = scene_with(settings(0.1, 1.0, GridLineStyle::Line)).whole();
        for (x, y) in [(19, 10), (20, 10), (10, 39), (10, 40), (0, 10), (99, 10)] {
            assert_eq!(pixel(&tile, x, y), BLACK, "({x}, {y})");
        }
        for (x, y) in [(17, 10), (22, 10), (10, 10)] {
            assert_eq!(pixel(&tile, x, y), background(), "({x}, {y})");
        }
    }

    #[test]
    fn grid_goes_over_what_was_drawn() {
        let mut scene = scene_with(settings(0.1, 1.0, GridLineStyle::Line));
        let floor = scene.map.layer_mut(LayerId::FIRST).unwrap();
        let item = filled(1, rect(0.0, 0.0, 5.0, 5.0), RED);
        floor.shapes_mut().push(item);
        let tile = scene.whole();
        assert_eq!(pixel(&tile, 20, 10), BLACK);
        assert_eq!(pixel(&tile, 10, 10), opaque(RED));
    }

    #[test]
    fn crossing_lines_do_not_add_their_opacity() {
        let tile = scene_with(settings(0.1, 0.5, GridLineStyle::Line)).whole();
        let line = pixel(&tile, 20, 10);
        assert_eq!(pixel(&tile, 20, 20), line);
        let half = background()[0] / 2;
        assert!(line[0].abs_diff(half) <= 1, "{line:?}");
    }

    #[test]
    fn very_thin_line_keeps_half_a_pixel() {
        let tile = scene_with(settings(0.001, 1.0, GridLineStyle::Line)).whole();
        let darkened = u16::from(pixel(&tile, 19, 10)[0]) + u16::from(pixel(&tile, 20, 10)[0]);
        let untouched = 2 * u16::from(background()[0]);
        assert!(untouched - darkened > 60, "{darkened} of {untouched}");
    }

    #[test]
    fn dots_have_the_width_of_the_line_and_two_widths_between_them() {
        let tile = scene_with(settings(0.1, 1.0, GridLineStyle::Dotted)).whole();
        for y in [6, 7, 12, 13] {
            assert_eq!(pixel(&tile, 20, y), BLACK, "dot at {y}");
        }
        for y in [8, 11, 14, 17] {
            assert_eq!(pixel(&tile, 20, y), background(), "gap at {y}");
        }
    }

    #[test]
    fn dots_are_identical_in_small_tiles() {
        let scene = scene_with(settings(0.07, 0.8, GridLineStyle::Dotted));
        let whole = scene.whole();
        for left in (0..100).step_by(9) {
            for top in (0..100).step_by(9) {
                let part = scene.tile(TileRect {
                    x: left,
                    y: top,
                    width: 9.min(100 - left),
                    height: 9.min(100 - top),
                });
                assert_same_pixels(&whole, &part, (left, top));
            }
        }
    }
}
