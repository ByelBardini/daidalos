//! A folha de contatos: várias imagens rotuladas numa grade, para escolher uma
//! pelo nome.

use thiserror::Error;
use tiny_skia::{FilterQuality, IntSize, Pixmap, PixmapPaint, Transform};

use super::paint::Mips;
use super::text::Typeface;
use super::{Mark, TextMark, Tile, TileRect, blank_tile, stamp};
use crate::document::{Color, MAP_BACKGROUND_DEFAULT};
use crate::export::opaque_png;
use crate::texture::{Bitmap, decode_rgba};

/// Colunas da grade.
const COLUMNS: u16 = 6;
/// Lado do quadro de cada imagem, em pixels.
const CELL: u16 = 160;
/// Altura da faixa do rótulo, embaixo do quadro.
const LABEL_BAND: u16 = 24;
/// Folga entre a imagem e a borda do quadro.
const MARGIN: u16 = 8;
const MAX_ITEMS: usize = 120;
const FONT_SIZE: f32 = 13.0;
const INK: Color = Color::rgb(0x2a, 0x24, 0x1a);

/// Uma imagem da folha e o rótulo que vai embaixo dela.
///
/// # Examples
///
/// Ver [`render_contact_sheet`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContactItem<'a> {
    /// O nome escrito embaixo.
    pub label: &'a str,
    /// O arquivo da imagem.
    pub png: &'a [u8],
}

/// Por que a folha não saiu.
///
/// # Examples
///
/// Ver [`render_contact_sheet`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ContactSheetError {
    /// Folha vazia ou com imagens demais.
    #[error("contact sheet must have 1..=120 items, got {count}")]
    ItemCount {
        /// Quantos vieram.
        count: usize,
    },
    /// A folha não pôde ser desenhada ou codificada.
    #[error("contact sheet must be drawn and encoded, got: {reason}")]
    Picture {
        /// O que falhou.
        reason: String,
    },
}

/// A folha em PNG: 6 colunas de quadros de 160 px, na ordem de `items`, cada
/// um com a imagem encolhida para caber e o rótulo embaixo. Imagem que não se
/// lê deixa o quadro vazio.
///
/// # Errors
///
/// [`ContactSheetError::ItemCount`] sem item ou com mais de 120.
///
/// # Examples
///
/// ```
/// use daidalos_core::render::{ContactItem, render_contact_sheet};
///
/// let items = [ContactItem { label: "barril", png: b"" }];
/// assert!(render_contact_sheet(&items)?.starts_with(b"\x89PNG"));
/// # Ok::<(), daidalos_core::render::ContactSheetError>(())
/// ```
pub fn render_contact_sheet(items: &[ContactItem<'_>]) -> Result<Vec<u8>, ContactSheetError> {
    let count = accepted_count(items.len())?;
    let rect = TileRect {
        x: 0,
        y: 0,
        width: u32::from(COLUMNS * CELL),
        height: u32::from(count.div_ceil(COLUMNS) * (CELL + LABEL_BAND)),
    };
    let mut tile = blank_tile(rect, MAP_BACKGROUND_DEFAULT).map_err(picture_error)?;
    let face = Typeface::embedded();
    let mut labels = Vec::new();
    for (item, at) in items.iter().zip(0..count) {
        let corner = (at % COLUMNS * CELL, at / COLUMNS * (CELL + LABEL_BAND));
        if let Some(image) = decode_rgba(item.png) {
            place(&mut tile, image, corner);
        }
        labels.push(label_of(&face, item.label, corner));
    }
    stamp(&mut tile, rect, &face, &labels);
    opaque_png(tile.width(), tile.height(), tile.rgba()).map_err(picture_error)
}

fn accepted_count(count: usize) -> Result<u16, ContactSheetError> {
    let fitting = u16::try_from(count).ok();
    let accepted = fitting.filter(|_| (1..=MAX_ITEMS).contains(&count));
    accepted.ok_or(ContactSheetError::ItemCount { count })
}

fn picture_error(cause: impl std::fmt::Display) -> ContactSheetError {
    ContactSheetError::Picture {
        reason: cause.to_string(),
    }
}

/// Desenha `image` no meio do quadro de canto `corner`, encolhida para caber;
/// menor que o quadro, sai no tamanho dela.
fn place(tile: &mut Tile, image: Bitmap, corner: (u16, u16)) {
    let drawn = fitting_size(&image);
    let mips = Mips::of(image);
    let level = mips.level_for(f64::from(drawn.0.max(drawn.1)));
    let Some(source) = pixmap_of(level) else {
        return;
    };
    let paint = PixmapPaint {
        quality: FilterQuality::Bilinear,
        ..PixmapPaint::default()
    };
    let transform = placed(level, drawn, corner);
    tile.pixmap
        .draw_pixmap(0, 0, source.as_ref(), &paint, transform, None);
}

/// O tamanho com que a imagem cabe no quadro, sem ampliar.
fn fitting_size(image: &Bitmap) -> (f32, f32) {
    let room = f32::from(CELL - 2 * MARGIN);
    let shrink = (room / dimension(image.width.max(image.height))).min(1.0);
    (
        dimension(image.width) * shrink,
        dimension(image.height) * shrink,
    )
}

/// Leva os pixels de `level` ao meio do quadro, no tamanho `drawn`.
fn placed(level: &Bitmap, drawn: (f32, f32), (left, top): (u16, u16)) -> Transform {
    let x = f32::from(left) + (f32::from(CELL) - drawn.0) / 2.0;
    let y = f32::from(top) + (f32::from(CELL) - drawn.1) / 2.0;
    let across = drawn.0 / dimension(level.width);
    let down = drawn.1 / dimension(level.height);
    Transform::from_row(across, 0.0, 0.0, down, x, y)
}

/// Os pixels já vêm pré-multiplicados, como o `tiny-skia` pede.
fn pixmap_of(image: &Bitmap) -> Option<Pixmap> {
    let size = IntSize::from_wh(image.width, image.height)?;
    Pixmap::from_vec(image.pixels.as_flattened().to_vec(), size)
}

/// O lado de uma imagem como `f32`: o decodificador não passa de `u16`.
fn dimension(side: u32) -> f32 {
    f32::from(u16::try_from(side).unwrap_or(u16::MAX))
}

/// O rótulo centrado embaixo do quadro, cortado com reticências se não couber.
fn label_of(face: &Typeface, label: &str, (left, top): (u16, u16)) -> Mark {
    let text = fitted(face, label, f32::from(CELL - MARGIN));
    let width = face.width(&text, FONT_SIZE);
    Mark::Text(TextMark {
        left: f32::from(left) + (f32::from(CELL) - width) / 2.0,
        middle: f32::from(top + CELL) + f32::from(LABEL_BAND) / 2.0,
        size: FONT_SIZE,
        color: INK,
        text,
    })
}

fn fitted(face: &Typeface, label: &str, room: f32) -> String {
    if face.width(label, FONT_SIZE) <= room {
        return label.to_owned();
    }
    let mut used = face.advance('…', FONT_SIZE);
    let fits = |letter: &char| {
        used += face.advance(*letter, FONT_SIZE);
        used <= room
    };
    let mut cut: String = label.chars().take_while(fits).collect();
    cut.push('…');
    cut
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::texture::{Bitmap, decode_rgba, png_of};

    const RED: [u8; 4] = [255, 0, 0, 255];
    const BACKGROUND: [u8; 4] = [0xd9, 0xcf, 0xb8, 255];

    fn red_png() -> Vec<u8> {
        png_of(4, &[RED; 16])
    }

    fn sheet(items: &[ContactItem<'_>]) -> Bitmap {
        decode_rgba(&render_contact_sheet(items).unwrap()).unwrap()
    }

    fn at(bitmap: &Bitmap, x: u32, y: u32) -> [u8; 4] {
        bitmap.pixels[usize::try_from(y * bitmap.width + x).unwrap()]
    }

    fn labelled(bitmap: &Bitmap, column: u32) -> bool {
        let left = column * 160;
        (160..184).any(|y| (left..left + 160).any(|x| at(bitmap, x, y) != BACKGROUND))
    }

    #[test]
    fn seven_items_take_two_rows_of_six_columns() {
        let png = red_png();
        let items = [ContactItem {
            label: "mesa",
            png: &png,
        }; 7];
        let found = sheet(&items);
        assert_eq!((found.width, found.height), (960, 368));
        assert_eq!(at(&found, 80, 184 + 80), RED);
        assert_eq!(at(&found, 240, 184 + 80), BACKGROUND);
    }

    #[test]
    fn label_is_written_below_the_image() {
        let png = red_png();
        let found = sheet(&[ContactItem {
            label: "barril",
            png: &png,
        }]);
        assert!(labelled(&found, 0));
        assert!(!labelled(&found, 1));
    }

    #[test]
    fn large_image_is_shrunk_to_fit_its_cell() {
        let png = png_of(600, &vec![RED; 600 * 300]);
        let found = sheet(&[ContactItem {
            label: "",
            png: &png,
        }]);
        assert_eq!(at(&found, 9, 80), RED);
        assert_eq!(at(&found, 150, 80), RED);
        assert_eq!(at(&found, 4, 80), BACKGROUND);
        assert_eq!(at(&found, 80, 30), BACKGROUND);
    }

    #[test]
    fn bytes_that_are_not_an_image_leave_an_empty_cell_with_the_label() {
        let png = red_png();
        let found = sheet(&[
            ContactItem {
                label: "quebrado",
                png: b"nao sou imagem",
            },
            ContactItem {
                label: "mesa",
                png: &png,
            },
        ]);
        assert_eq!(at(&found, 80, 80), BACKGROUND);
        assert!(labelled(&found, 0));
        assert_eq!(at(&found, 240, 80), RED);
    }

    #[test]
    fn long_label_is_cut_inside_its_cell() {
        let found = sheet(&[ContactItem {
            label: "uma estante de livros antigos encostada na parede norte",
            png: b"",
        }]);
        assert!(labelled(&found, 0));
        assert!(!labelled(&found, 1));
    }

    #[test]
    fn empty_list_is_refused_citing_zero() {
        let refused = render_contact_sheet(&[]).unwrap_err();
        assert_eq!(
            refused.to_string(),
            "contact sheet must have 1..=120 items, got 0"
        );
    }

    #[test]
    fn more_than_120_items_are_refused_citing_the_count() {
        let items = [ContactItem {
            label: "a",
            png: b"",
        }; 121];
        let refused = render_contact_sheet(&items);
        assert_eq!(refused, Err(ContactSheetError::ItemCount { count: 121 }));
        assert!(render_contact_sheet(&items[..120]).is_ok_and(|png| !png.is_empty()));
    }
}
