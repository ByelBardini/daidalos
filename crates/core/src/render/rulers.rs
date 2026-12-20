//! As réguas da imagem de conferência: o número das células numa faixa em cima
//! e à esquerda do mapa.

use super::canvas::whole;
use super::text::Typeface;
use super::{Mark, RenderError, TextMark, Tile, TileRect, blank_tile, stamp};
use crate::document::{Color, ExportArea};
use crate::texture::Bitmap;

/// Largura da faixa de cada régua, em pixels.
pub(crate) const RULER_BAND: u32 = 32;
/// O fundo das faixas e o texto, os da legenda da imagem do mestre.
const BAND_COLOR: Color = Color::rgb(0xf1, 0xea, 0xdb);
const INK: Color = Color::rgb(0x2a, 0x24, 0x1a);
const FONT_SIZE: f32 = 11.0;
/// Vão mínimo entre dois números e entre o número e o mapa.
const GAP: f32 = 4.0;
/// Comprimento da marca na borda de cada célula numerada.
const TICK: u32 = 4;
/// Folga à direita dos números da faixa da esquerda: a marca e um respiro.
const TICK_ROOM: f32 = 7.0;
/// Passos de numeração, do mais denso ao mais ralo.
const STEPS: [i32; 9] = [1, 5, 10, 25, 50, 100, 250, 500, 1000];

/// `map`, o desenho de `area`, com o número das células numa faixa em cima e
/// outra à esquerda.
pub(crate) fn ruled(map: &Bitmap, area: ExportArea) -> Result<Tile, RenderError> {
    let rect = TileRect {
        x: 0,
        y: 0,
        width: map.width.saturating_add(RULER_BAND),
        height: map.height.saturating_add(RULER_BAND),
    };
    let mut tile = blank_tile(rect, BAND_COLOR)?;
    copy_map(&mut tile, map);
    let face = Typeface::embedded();
    let marks = marks_of(&face, map, area);
    for &(x, y, width, height) in &marks.ticks {
        fill(&mut tile, (x, y), (width, height), INK);
    }
    stamp(&mut tile, rect, &face, &marks.numbers);
    Ok(tile)
}

/// Os números e as marcas das duas faixas.
struct Marks {
    numbers: Vec<Mark>,
    /// Retângulos `(x, y, largura, altura)` em pixels da imagem.
    ticks: Vec<(u32, u32, u32, u32)>,
}

fn marks_of(face: &Typeface, map: &Bitmap, area: ExportArea) -> Marks {
    let origin = area.origin();
    let step = label_step(
        cell_side(map.width, area.columns()),
        widest_number(face, area),
    );
    let mut marks = Marks {
        numbers: Vec::new(),
        ticks: Vec::new(),
    };
    let top = Axis::new(map.width, area.columns(), origin.x());
    top.mark_top(&mut marks, face, step);
    let left = Axis::new(map.height, area.rows(), origin.y());
    left.mark_left(&mut marks, face, step);
    marks
}

/// Um eixo do mapa: a célula em pixels, quantas são e o número da primeira.
struct Axis {
    cell: f32,
    cells: u32,
    origin: i32,
}

impl Axis {
    fn new(length: u32, cells: u32, origin: i32) -> Self {
        Self {
            cell: cell_side(length, cells),
            cells,
            origin,
        }
    }

    fn mark_top(&self, marks: &mut Marks, face: &Typeface, step: i32) {
        let band = pixels(RULER_BAND);
        for (number, center) in labels(self.origin, self.cells, self.cell, step) {
            let text = number.to_string();
            let left = band + center - face.width(&text, FONT_SIZE) / 2.0;
            marks.numbers.push(number_at(text, left, band / 2.0));
            let edge = RULER_BAND + rounded(center - self.cell / 2.0);
            marks.ticks.push((edge, RULER_BAND - TICK, 1, TICK));
        }
    }

    fn mark_left(&self, marks: &mut Marks, face: &Typeface, step: i32) {
        let band = pixels(RULER_BAND);
        for (number, center) in labels(self.origin, self.cells, self.cell, step) {
            let text = number.to_string();
            let left = band - TICK_ROOM - face.width(&text, FONT_SIZE);
            marks.numbers.push(number_at(text, left, band + center));
            let edge = RULER_BAND + rounded(center - self.cell / 2.0);
            marks.ticks.push((RULER_BAND - TICK, edge, TICK, 1));
        }
    }
}

fn number_at(text: String, left: f32, middle: f32) -> Mark {
    Mark::Text(TextMark {
        left,
        middle,
        size: FONT_SIZE,
        color: INK,
        text,
    })
}

/// O número mais largo que pode aparecer: o de uma das pontas dos eixos.
fn widest_number(face: &Typeface, area: ExportArea) -> f32 {
    let ends = |origin: i32, cells: u32| {
        let last = origin.saturating_add_unsigned(cells.saturating_sub(1));
        [origin, last]
    };
    let origin = area.origin();
    let numbers = ends(origin.x(), area.columns())
        .into_iter()
        .chain(ends(origin.y(), area.rows()));
    numbers
        .map(|number| face.width(&number.to_string(), FONT_SIZE))
        .fold(0.0, f32::max)
}

/// De quantas em quantas células se numera, para os números não se tocarem.
fn label_step(cell: f32, widest: f32) -> i32 {
    let fits = |step: &i32| cell * cells_of(*step) >= widest + GAP;
    STEPS
        .into_iter()
        .find(fits)
        .unwrap_or(STEPS[STEPS.len() - 1])
}

/// Os números das células do eixo e o centro de cada um, em pixels do mapa.
fn labels(origin: i32, cells: u32, cell: f32, step: i32) -> Vec<(i32, f32)> {
    let offsets = 0..u16::try_from(cells).unwrap_or(u16::MAX);
    let numbered = offsets.map(|offset| {
        let number = origin.saturating_add(i32::from(offset));
        (number, (f32::from(offset) + 0.5) * cell)
    });
    numbered
        .filter(|(number, _)| number.rem_euclid(step.max(1)) == 0)
        .collect()
}

fn cell_side(pixels_of_axis: u32, cells: u32) -> f32 {
    pixels(pixels_of_axis) / pixels(cells.max(1))
}

fn cells_of(step: i32) -> f32 {
    f32::from(u16::try_from(step).unwrap_or(u16::MAX))
}

/// Lados de imagem e células cabem em `u16`.
fn pixels(count: u32) -> f32 {
    f32::from(u16::try_from(count).unwrap_or(u16::MAX))
}

fn rounded(value: f32) -> u32 {
    u32::try_from(whole(value.round())).unwrap_or(0)
}

fn copy_map(tile: &mut Tile, map: &Bitmap) {
    let width = usize::try_from(map.width).unwrap_or(0).max(1);
    for (row, y) in map.pixels.chunks_exact(width).zip(RULER_BAND..) {
        for (&rgba, x) in row.iter().zip(RULER_BAND..) {
            put(tile, (x, y), rgba);
        }
    }
}

fn fill(tile: &mut Tile, (x, y): (u32, u32), (width, height): (u32, u32), color: Color) {
    let rgba = [color.red(), color.green(), color.blue(), u8::MAX];
    for row in y..y.saturating_add(height) {
        for column in x..x.saturating_add(width) {
            put(tile, (column, row), rgba);
        }
    }
}

/// Grava o pixel; fora da imagem, nada.
fn put(tile: &mut Tile, (x, y): (u32, u32), rgba: [u8; 4]) {
    if x >= tile.width() {
        return;
    }
    let at = u64::from(y) * u64::from(tile.width()) + u64::from(x);
    let Ok(at) = usize::try_from(at) else {
        return;
    };
    if let Some(pixel) = tile.pixmap.data_mut().as_chunks_mut::<4>().0.get_mut(at) {
        *pixel = rgba;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::CellCoord;

    fn gray(width: u32, height: u32) -> Bitmap {
        let count = usize::try_from(width * height).unwrap();
        Bitmap {
            width,
            height,
            pixels: vec![[90, 90, 90, 255]; count],
        }
    }

    fn at(tile: &Tile, x: u32, y: u32) -> [u8; 4] {
        let start = usize::try_from((y * tile.width() + x) * 4).unwrap();
        tile.rgba()[start..start + 4].try_into().unwrap()
    }

    fn differs_from_the_band(
        tile: &Tile,
        xs: std::ops::Range<u32>,
        ys: std::ops::Range<u32>,
    ) -> bool {
        let band = at(tile, 0, 0);
        ys.clone()
            .any(|y| xs.clone().any(|x| at(tile, x, y) != band))
    }

    #[test]
    fn map_pixels_sit_after_the_two_bands() {
        let area = ExportArea::new(CellCoord::new(0, 0), 2, 1).unwrap();
        let tile = ruled(&gray(140, 70), area).unwrap();
        assert_eq!((tile.width(), tile.height()), (172, 102));
        assert_eq!(at(&tile, 32, 32), [90, 90, 90, 255]);
        assert_eq!(at(&tile, 171, 101), [90, 90, 90, 255]);
        assert_ne!(at(&tile, 31, 101), [90, 90, 90, 255]);
    }

    #[test]
    fn both_bands_carry_numbers() {
        let area = ExportArea::new(CellCoord::new(-3, -3), 2, 2).unwrap();
        let tile = ruled(&gray(140, 140), area).unwrap();
        // O número fica no meio da célula, longe das marcas das bordas.
        assert!(differs_from_the_band(&tile, 57..78, 8..24));
        assert!(differs_from_the_band(&tile, 8..28, 60..74));
    }

    #[test]
    fn wide_cells_are_numbered_one_by_one() {
        assert_eq!(label_step(24.0, 14.0), 1);
    }

    #[test]
    fn small_cells_are_numbered_every_five() {
        assert_eq!(label_step(10.0, 14.0), 5);
    }

    #[test]
    fn tiny_cells_take_a_longer_step_so_numbers_do_not_overlap() {
        assert_eq!(label_step(1.6, 30.0), 25);
    }

    #[test]
    fn numbers_follow_the_cells_including_negative_ones() {
        let found = labels(-2, 4, 10.0, 1);
        assert_eq!(found, [(-2, 5.0), (-1, 15.0), (0, 25.0), (1, 35.0)]);
    }

    #[test]
    fn step_of_five_numbers_only_multiples_of_five() {
        let numbers: Vec<i32> = labels(-7, 13, 10.0, 5).iter().map(|&(n, _)| n).collect();
        assert_eq!(numbers, [-5, 0, 5]);
    }
}
