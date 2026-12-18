//! O que a imagem do mestre desenha por cima: o pino de cada nota no mapa, o
//! pino da legenda e as linhas de texto. Tudo em pixels da imagem final.

use tiny_skia::{LineCap, LineJoin, Path, PathBuilder, Pixmap, Stroke};

use super::canvas::Projection;
use super::text::{TextLine, Typeface};
use super::{RenderError, Surface, Tile, TileRect, pixel_rect};
use crate::document::{Color, NoteIcon, OutlineStep};
use crate::geometry::{PixelsPerCell, WorldPoint};

/// O escuro do contorno, do ícone e do selo.
const DARK: Color = Color::rgb(0x15, 0x12, 0x0d);
/// O número dentro do selo.
const BADGE_TEXT: Color = Color::rgb(0xf1, 0xea, 0xdb);

// Proporções do pino aprovado no mockup, desenhado lá com 30 px de lado.
const RADIUS: f32 = 4.0 / 30.0;
const OUTLINE: f32 = 1.5 / 30.0;
const ICON_INSET: f32 = 5.0 / 30.0;
const ICON_SIDE: f32 = 20.0 / 30.0;
const ICON_STROKE: f32 = 2.0 / 24.0;
/// O lado do quadro em que o `NoteIcon::outline` é dado.
const ICON_FRAME: f32 = 24.0;
const BADGE_LEFT: f32 = 20.0 / 30.0;
const BADGE_TOP: f32 = -9.0 / 30.0;
const BADGE_WIDTH: f32 = 19.0 / 30.0;
const BADGE_HEIGHT: f32 = 17.0 / 30.0;
const BADGE_RADIUS: f32 = 3.0 / 30.0;
const BADGE_PADDING: f32 = 3.0 / 30.0;
const BADGE_FONT: f32 = 12.0 / 30.0;
const LEGEND_FONT: f32 = 0.5;
const LEGEND_TEXT_ROOM: f32 = 0.84;
/// Alça de Bézier de um quarto de círculo, em raios.
const ARC: f32 = 0.552_285;

/// O quadrado de um pino, em pixels da imagem.
pub(crate) struct Pin {
    pub(crate) left: f32,
    pub(crate) top: f32,
    pub(crate) side: f32,
    pub(crate) color: Color,
    pub(crate) number: usize,
}

/// Uma peça da imagem do mestre.
pub(crate) enum Mark {
    /// O pino no mapa: ícone dentro, número no selo do canto superior direito.
    MapPin(Pin, NoteIcon),
    /// O pino da legenda: o número no lugar do ícone.
    LegendPin(Pin),
    /// Uma linha de texto, centrada na altura `middle`.
    Text(TextMark),
}

/// Um [`TextLine`] dono do próprio texto.
pub(crate) struct TextMark {
    pub(crate) left: f32,
    pub(crate) middle: f32,
    pub(crate) size: f32,
    pub(crate) color: Color,
    pub(crate) text: String,
}

impl TextMark {
    fn borrowed(&self) -> TextLine<'_> {
        TextLine {
            text: &self.text,
            left: self.left,
            middle: self.middle,
            size: self.size,
            color: self.color,
        }
    }
}

/// Um ladrilho de uma cor só.
pub(crate) fn blank_tile(rect: TileRect, color: Color) -> Result<Tile, RenderError> {
    let refused = RenderError::TileSize { rect };
    let mut pixmap = Pixmap::new(rect.width, rect.height).ok_or(refused)?;
    let fill = tiny_skia::Color::from_rgba8(color.red(), color.green(), color.blue(), u8::MAX);
    pixmap.fill(fill);
    Ok(Tile { pixmap })
}

/// Copia `part` para o canto superior esquerdo de `tile`; o que não cabe fica
/// de fora.
pub(crate) fn paste(tile: &mut Tile, part: &Tile) {
    let (Ok(from), Ok(to)) = (usize::try_from(part.width()), usize::try_from(tile.width())) else {
        return;
    };
    let width = from.min(to) * 4;
    let rows = tile.pixmap.data_mut().chunks_exact_mut(to * 4);
    for (row, source) in rows.zip(part.rgba().chunks_exact(from * 4)) {
        row[..width].copy_from_slice(&source[..width]);
    }
}

/// Desenha as peças em `tile`, que é o pedaço `rect` da imagem: o que cai fora
/// dele é cortado.
pub(crate) fn stamp(tile: &mut Tile, rect: TileRect, face: &Typeface, marks: &[Mark]) {
    let (Some(region), Ok(corner)) = (pixel_rect(rect), WorldPoint::new(0.0, 0.0)) else {
        return;
    };
    let projection = Projection {
        corner,
        pixels_per_cell: PixelsPerCell::DEFAULT,
    };
    let mut surface = Surface::new(projection, region, &mut tile.pixmap);
    for mark in marks {
        draw(&mut surface, face, mark);
    }
}

fn draw(surface: &mut Surface<'_>, face: &Typeface, mark: &Mark) {
    match mark {
        Mark::MapPin(pin, icon) => {
            body(surface, pin);
            paint(surface, icon_path(*icon, pin), DARK);
            badge(surface, face, pin);
        }
        Mark::LegendPin(pin) => {
            body(surface, pin);
            legend_number(surface, face, pin);
        }
        Mark::Text(line) => face.draw(surface, &line.borrowed()),
    }
}

fn body(surface: &mut Surface<'_>, pin: &Pin) {
    let side = pin.side;
    let Some(square) = rounded(pin.left, pin.top, (side, side), RADIUS * side) else {
        return;
    };
    let outline = square.stroke(&pen(OUTLINE * side), 1.0);
    paint(surface, Some(square), pin.color);
    paint(surface, outline, DARK);
}

fn badge(surface: &mut Surface<'_>, face: &Typeface, pin: &Pin) {
    let (left, top, side) = (pin.left, pin.top, pin.side);
    let text = pin.number.to_string();
    let em = BADGE_FONT * side;
    let text_width = face.width(&text, em);
    let width = (BADGE_WIDTH * side).max(text_width + 2.0 * BADGE_PADDING * side);
    let (x, y) = (left + BADGE_LEFT * side, top + BADGE_TOP * side);
    let height = BADGE_HEIGHT * side;
    paint(
        surface,
        rounded(x, y, (width, height), BADGE_RADIUS * side),
        DARK,
    );
    let line = TextLine {
        text: &text,
        left: x + (width - text_width) / 2.0,
        middle: y + height / 2.0,
        size: em,
        color: BADGE_TEXT,
    };
    face.draw(surface, &line);
}

fn legend_number(surface: &mut Surface<'_>, face: &Typeface, pin: &Pin) {
    let (left, top, side) = (pin.left, pin.top, pin.side);
    let text = pin.number.to_string();
    let wanted = LEGEND_FONT * side;
    let fit = LEGEND_TEXT_ROOM * side / face.width(&text, wanted);
    let em = wanted * fit.min(1.0);
    let line = TextLine {
        text: &text,
        left: left + (side - face.width(&text, em)) / 2.0,
        middle: top + side / 2.0,
        size: em,
        color: DARK,
    };
    face.draw(surface, &line);
}

fn icon_path(icon: NoteIcon, pin: &Pin) -> Option<Path> {
    let side = pin.side;
    let scale = ICON_SIDE * side / ICON_FRAME;
    let (left, top) = (pin.left + ICON_INSET * side, pin.top + ICON_INSET * side);
    let mut path = PathBuilder::new();
    for step in icon.outline() {
        match *step {
            OutlineStep::MoveTo { x, y } => path.move_to(left + x * scale, top + y * scale),
            OutlineStep::LineTo { x, y } => path.line_to(left + x * scale, top + y * scale),
            OutlineStep::Close => path.close(),
        }
    }
    let pen = Stroke {
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..pen(ICON_STROKE * ICON_SIDE * side)
    };
    path.finish()?.stroke(&pen, 1.0)
}

fn pen(width: f32) -> Stroke {
    Stroke {
        width,
        ..Stroke::default()
    }
}

fn rounded(left: f32, top: f32, (width, height): (f32, f32), radius: f32) -> Option<Path> {
    let (right, bottom) = (left + width, top + height);
    let mut path = PathBuilder::new();
    path.move_to(left + radius, top);
    corner(&mut path, (right, top), [(1.0, 0.0), (0.0, 1.0)], radius);
    corner(
        &mut path,
        (right, bottom),
        [(0.0, 1.0), (-1.0, 0.0)],
        radius,
    );
    corner(
        &mut path,
        (left, bottom),
        [(-1.0, 0.0), (0.0, -1.0)],
        radius,
    );
    corner(&mut path, (left, top), [(0.0, -1.0), (1.0, 0.0)], radius);
    path.close();
    path.finish()
}

/// O lado que chega em `(x, y)` e o arco que sai dele; as direções são a do
/// lado que chega e a do que sai.
fn corner(path: &mut PathBuilder, (x, y): (f32, f32), sides: [(f32, f32); 2], radius: f32) {
    let [came, went] = sides;
    let before = |by: f32| (x - came.0 * by, y - came.1 * by);
    let after = |by: f32| (x + went.0 * by, y + went.1 * by);
    let handle = radius * (1.0 - ARC);
    let (start, end) = (before(radius), after(radius));
    let (first, second) = (before(handle), after(handle));
    path.line_to(start.0, start.1);
    path.cubic_to(first.0, first.1, second.0, second.1, end.0, end.1);
}

fn paint(surface: &mut Surface<'_>, path: Option<Path>, color: Color) {
    let Some(path) = path else {
        return;
    };
    let ink = [color.red(), color.green(), color.blue(), u8::MAX];
    surface.paint(&path, |_, _| ink);
}

#[cfg(test)]
mod tests {
    use super::*;

    const GREEN: Color = Color::rgb(0, 200, 0);

    fn stamped(rect: TileRect, mark: Mark) -> Tile {
        let mut tile = blank_tile(rect, Color::rgb(255, 255, 255)).unwrap();
        stamp(&mut tile, rect, &Typeface::embedded(), &[mark]);
        tile
    }

    fn pixel(tile: &Tile, x: usize, y: usize) -> [u8; 4] {
        let width = usize::try_from(tile.width()).unwrap();
        tile.rgba().as_chunks::<4>().0[y * width + x]
    }

    fn whole_tile(y: u32, height: u32) -> TileRect {
        TileRect {
            x: 0,
            y,
            width: 120,
            height,
        }
    }

    fn map_pin(icon: NoteIcon) -> Mark {
        let pin = Pin {
            left: 20.0,
            top: 30.0,
            side: 60.0,
            color: GREEN,
            number: 7,
        };
        Mark::MapPin(pin, icon)
    }

    #[test]
    fn map_pin_has_the_note_color_inside_and_the_dark_badge_on_the_top_right() {
        let tile = stamped(whole_tile(0, 120), map_pin(NoteIcon::Danger));
        assert_eq!(pixel(&tile, 26, 84), [0, 200, 0, 255]);
        assert_eq!(pixel(&tile, 62, 15), [0x15, 0x12, 0x0d, 255]);
        assert_eq!(pixel(&tile, 5, 5), [255, 255, 255, 255]);
    }

    #[test]
    fn each_icon_draws_a_different_pin() {
        let drawn: Vec<Tile> = NoteIcon::ALL
            .into_iter()
            .map(|icon| stamped(whole_tile(0, 120), map_pin(icon)))
            .collect();
        for (at, tile) in drawn.iter().enumerate() {
            assert!(!drawn[at + 1..].contains(tile), "{:?}", NoteIcon::ALL[at]);
        }
    }

    #[test]
    fn legend_number_stays_inside_the_pin_even_with_six_digits() {
        let mark = Mark::LegendPin(Pin {
            left: 40.0,
            top: 40.0,
            side: 30.0,
            color: GREEN,
            number: 888_888,
        });
        let tile = stamped(whole_tile(0, 120), mark);
        for x in (0..39).chain(71..120) {
            assert_eq!(pixel(&tile, x, 55), [255, 255, 255, 255], "column {x}");
        }
    }

    #[test]
    fn text_cut_by_the_tile_border_has_the_same_pixels_as_in_one_tile() {
        let line = || {
            Mark::Text(TextMark {
                left: 4.0,
                middle: 40.0,
                size: 30.0,
                color: DARK,
                text: "Ção".to_owned(),
            })
        };
        let whole = stamped(whole_tile(0, 80), line());
        let top = stamped(whole_tile(0, 40), line());
        let bottom = stamped(whole_tile(40, 40), line());
        assert_eq!(whole.rgba(), [top.rgba(), bottom.rgba()].concat());
    }

    #[test]
    fn paste_copies_the_part_to_the_top_left_corner() {
        let mut tile = blank_tile(whole_tile(0, 10), GREEN).unwrap();
        let small = TileRect {
            x: 0,
            y: 0,
            width: 30,
            height: 4,
        };
        paste(&mut tile, &blank_tile(small, DARK).unwrap());
        assert_eq!(pixel(&tile, 29, 3), [0x15, 0x12, 0x0d, 255]);
        assert_eq!(pixel(&tile, 30, 3), [0, 200, 0, 255]);
        assert_eq!(pixel(&tile, 29, 4), [0, 200, 0, 255]);
    }
}
