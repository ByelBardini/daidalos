//! O layout da imagem do mestre: onde cai cada pino do mapa e, na coluna da
//! legenda, o nome do mapa e o pino e o texto de cada nota.

use crate::document::{Color, ExportArea, NumberedNote};
use crate::export::ImageSize;
use crate::geometry::PixelsPerCell;
use crate::render::{Mark, Pin, TextMark, Typeface};

/// O fundo da legenda e do que sobra abaixo do mapa.
pub(super) const PARCHMENT: Color = Color::rgb(0xf1, 0xea, 0xdb);
const INK: Color = Color::rgb(0x2a, 0x24, 0x1a);
/// Lado do pino no mapa, em células.
const PIN_CELLS: f32 = 0.7;
/// Largura da coluna, em células.
const COLUMN_CELLS: f32 = 8.0;
const FONT_CELLS: f32 = 0.28;
const MIN_FONT: f32 = 12.0;
// Em tamanhos de fonte, pelas proporções da legenda aprovada no mockup.
const PADDING: f32 = 1.4;
const PIN_SIDE: f32 = 2.0;
const PIN_GAP: f32 = 0.7;
const ITEM_GAP: f32 = 1.15;
const LINE: f32 = 1.45;
const TITLE_SIZE: f32 = 1.29;
/// A margem nunca come mais que esta fração da coluna, que é estreita com
/// poucos pixels por célula.
const MAX_PADDING_SHARE: f32 = 1.0 / 16.0;

/// A imagem do mestre já medida.
pub(super) struct Sheet {
    /// A imagem inteira.
    pub(super) size: ImageSize,
    /// O pedaço dela que é o mapa, no canto superior esquerdo.
    pub(super) map: ImageSize,
    pub(super) pins: Vec<Mark>,
    pub(super) legend: Vec<Mark>,
}

pub(super) fn map_pins(
    area: ExportArea,
    pixels_per_cell: PixelsPerCell,
    notes: &[NumberedNote<'_>],
) -> Vec<Mark> {
    let (corner, zoom) = (area.bounds().min(), pixels_per_cell.get());
    let side = PIN_CELLS * zoom;
    let pin = |entry: &NumberedNote<'_>| {
        let square = Pin {
            left: (entry.note.position.x() - corner.x()) * zoom - side / 2.0,
            top: (entry.note.position.y() - corner.y()) * zoom - side / 2.0,
            side,
            color: entry.note.color,
            number: entry.number,
        };
        Mark::MapPin(square, entry.note.icon)
    };
    notes.iter().map(pin).collect()
}

/// As medidas da coluna, em pixels.
pub(super) struct Layout<'a> {
    face: &'a Typeface,
    map: ImageSize,
    column: u32,
    font: f32,
    padding: f32,
    /// Largura útil da coluna, sem as margens.
    inner: f32,
}

impl<'a> Layout<'a> {
    pub(super) fn new(face: &'a Typeface, map: ImageSize, pixels_per_cell: PixelsPerCell) -> Self {
        let zoom = pixels_per_cell.get();
        let column = whole_pixels((COLUMN_CELLS * zoom).round());
        let width = COLUMN_CELLS * zoom;
        let font = (FONT_CELLS * zoom).max(MIN_FONT);
        let padding = (PADDING * font).min(MAX_PADDING_SHARE * width);
        Self {
            face,
            map,
            column,
            font,
            padding,
            inner: width - 2.0 * padding,
        }
    }

    pub(super) fn sheet(&self, title: &str, pins: Vec<Mark>, notes: &[NumberedNote<'_>]) -> Sheet {
        let mut legend = Vec::new();
        let mut top = self.padding + self.title(title, &mut legend);
        for entry in notes {
            top += ITEM_GAP * self.font;
            top += self.item(entry, top, &mut legend);
        }
        let height = whole_pixels((top + self.padding).ceil());
        Sheet {
            size: ImageSize {
                width: self.map.width.saturating_add(self.column),
                height: self.map.height.max(height),
            },
            map: self.map,
            pins,
            legend,
        }
    }

    fn left(&self) -> f32 {
        real(self.map.width) + self.padding
    }

    /// Põe o nome do mapa no alto e devolve a altura dele.
    fn title(&self, title: &str, legend: &mut Vec<Mark>) -> f32 {
        let size = TITLE_SIZE * self.font;
        let lines = wrapped(title, self.inner, |letter| self.face.advance(letter, size));
        Self::lines(lines, (self.left(), self.padding, size), legend)
    }

    /// Põe o pino e o texto de uma nota a partir de `top` e devolve a altura.
    fn item(&self, entry: &NumberedNote<'_>, top: f32, legend: &mut Vec<Mark>) -> f32 {
        let side = PIN_SIDE * self.font;
        legend.push(Mark::LegendPin(Pin {
            left: self.left(),
            top,
            side,
            color: entry.note.color,
            number: entry.number,
        }));
        let indent = side + PIN_GAP * self.font;
        let room = self.inner - indent;
        let advance = |letter| self.face.advance(letter, self.font);
        let lines = wrapped(entry.note.text.as_str(), room, advance);
        // A primeira linha fica na altura do meio do pino.
        let first = top + (side - LINE * self.font) / 2.0;
        let text = Self::lines(lines, (self.left() + indent, first, self.font), legend);
        side.max(first - top + text)
    }

    fn lines(
        lines: Vec<String>,
        (left, top, size): (f32, f32, f32),
        legend: &mut Vec<Mark>,
    ) -> f32 {
        let step = LINE * size;
        let mut middle = top + step / 2.0;
        for text in lines {
            legend.push(Mark::Text(TextMark {
                left,
                middle,
                size,
                color: INK,
                text,
            }));
            middle += step;
        }
        middle - step / 2.0 - top
    }
}

/// As linhas de `text` em `room` pixels: quebra por palavra, por caractere a
/// palavra que não cabe sozinha, e mantém os `\n`. Texto vazio não tem linha.
fn wrapped(text: &str, room: f32, advance: impl Fn(char) -> f32) -> Vec<String> {
    if text.trim().is_empty() {
        return Vec::new();
    }
    let mut wrap = Wrap {
        room,
        advance,
        lines: Vec::new(),
        line: String::new(),
        width: 0.0,
    };
    for paragraph in text.trim_end().split('\n') {
        for word in paragraph.split_whitespace() {
            wrap.word(word);
        }
        wrap.end_line();
    }
    wrap.lines
}

struct Wrap<F> {
    room: f32,
    advance: F,
    lines: Vec<String>,
    line: String,
    width: f32,
}

impl<F: Fn(char) -> f32> Wrap<F> {
    fn word(&mut self, word: &str) {
        let width: f32 = word.chars().map(&self.advance).sum();
        if !self.line.is_empty() {
            let space = (self.advance)(' ');
            if self.width + space + width <= self.room {
                self.line.push(' ');
                self.line.push_str(word);
                self.width += space + width;
                return;
            }
            self.end_line();
        }
        for letter in word.chars() {
            self.letter(letter);
        }
    }

    fn letter(&mut self, letter: char) {
        let width = (self.advance)(letter);
        if !self.line.is_empty() && self.width + width > self.room {
            self.end_line();
        }
        self.line.push(letter);
        self.width += width;
    }

    fn end_line(&mut self) {
        self.lines.push(std::mem::take(&mut self.line));
        self.width = 0.0;
    }
}

#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "o valor já vem arredondado; o `as` de float satura em 0 e em u32::MAX"
)]
fn whole_pixels(value: f32) -> u32 {
    value as u32
}

#[expect(
    clippy::as_conversions,
    clippy::cast_precision_loss,
    reason = "a largura do mapa vai até 400.000 px, exata em f32"
)]
fn real(pixels: u32) -> f32 {
    pixels as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cada letra com 10 px, para as contas saírem de cabeça.
    fn lines(text: &str, room: f32) -> Vec<String> {
        wrapped(text, room, |_| 10.0)
    }

    #[test]
    fn words_that_fit_share_a_line_and_the_next_one_goes_down() {
        assert_eq!(lines("rei de sal", 60.0), ["rei de", "sal"]);
        assert_eq!(lines("rei de sal", 100.0), ["rei de sal"]);
    }

    #[test]
    fn word_wider_than_the_column_is_broken_by_character() {
        assert_eq!(lines("abcdefgh", 30.0), ["abc", "def", "gh"]);
        assert_eq!(lines("um abcde", 30.0), ["um", "abc", "de"]);
    }

    #[test]
    fn line_breaks_are_kept_including_the_blank_line() {
        assert_eq!(lines("um\n\ndois", 100.0), ["um", "", "dois"]);
        assert_eq!(lines("um\r\ndois\n", 100.0), ["um", "dois"]);
    }

    #[test]
    fn empty_or_blank_text_has_no_line() {
        assert_eq!(lines("", 100.0), Vec::<String>::new());
        assert_eq!(lines(" \n ", 100.0), Vec::<String>::new());
    }

    #[test]
    fn accented_letters_count_as_one_character_each() {
        assert_eq!(lines("çãoção", 30.0), ["ção", "ção"]);
    }

    #[test]
    fn column_narrower_than_a_letter_still_advances_one_letter_per_line() {
        assert_eq!(lines("abc", 5.0), ["a", "b", "c"]);
    }

    fn layout(face: &Typeface, pixels_per_cell: f32) -> Layout<'_> {
        let map = ImageSize {
            width: 100,
            height: 10,
        };
        Layout::new(face, map, PixelsPerCell::new(pixels_per_cell).unwrap())
    }

    #[test]
    fn column_is_8_cells_wide() {
        let face = Typeface::embedded();
        assert_eq!(layout(&face, 50.0).column, 400);
        assert_eq!(layout(&face, 70.0).column, 560);
    }

    #[test]
    fn font_is_028_of_a_cell_and_never_below_12_px() {
        let face = Typeface::embedded();
        assert!((layout(&face, 100.0).font - 28.0).abs() < 1e-3);
        assert!((layout(&face, 20.0).font - 12.0).abs() < 1e-3);
    }

    #[test]
    fn sheet_without_text_is_as_wide_as_the_map_plus_the_column() {
        let face = Typeface::embedded();
        let sheet = layout(&face, 50.0).sheet("Cripta", Vec::new(), &[]);
        assert_eq!(sheet.size.width, 500);
        assert!(sheet.size.height > 40 && sheet.size.height < 100);
    }
}
