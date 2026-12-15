use super::options::ImageFormat;
use crate::document::ExportArea;
use crate::geometry::PixelsPerCell;

/// Lado a partir do qual a imagem é grande para as mesas virtuais.
const LARGE_SIDE: u32 = 16_384;
/// Memória da imagem a partir da qual ela é grande: 1 GiB.
const LARGE_BYTES: u64 = 1 << 30;
const WEBP_MAX_SIDE: u32 = 16_383;
const JPEG_MAX_SIDE: u32 = 65_535;

/// O tamanho da imagem, em pixels.
///
/// # Examples
///
/// ```
/// use daidalos_core::export::ImageSize;
///
/// let size = ImageSize { width: 840, height: 560 };
/// assert_eq!(size.memory_bytes(), 1_881_600);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageSize {
    /// Largura em pixels.
    pub width: u32,
    /// Altura em pixels.
    pub height: u32,
}

/// Se dá para gerar a imagem naquele formato.
///
/// # Examples
///
/// ```
/// use daidalos_core::export::{ImageFormat, ImageSize, SizeVerdict};
///
/// let size = ImageSize { width: 20_000, height: 100 };
/// assert_eq!(size.verdict(ImageFormat::Png), SizeVerdict::Large);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeVerdict {
    /// Cabe sem ressalva.
    Fits,
    /// Passa de 16.384 px de lado ou de 1 GiB: avisa e deixa exportar.
    Large,
    /// Passa do maior lado que o formato grava.
    OverFormat {
        /// O maior lado do formato, em pixels.
        max_side: u32,
    },
}

impl ImageSize {
    /// As células da área vezes os pixels por célula, arredondado ao pixel.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::ExportArea;
    /// use daidalos_core::export::ImageSize;
    /// use daidalos_core::geometry::{CellCoord, PixelsPerCell};
    ///
    /// let area = ExportArea::new(CellCoord::new(0, 0), 12, 8)?;
    /// let size = ImageSize::of(area, PixelsPerCell::DEFAULT);
    /// assert_eq!(size, ImageSize { width: 840, height: 560 });
    /// # Ok::<(), daidalos_core::document::ExportAreaError>(())
    /// ```
    #[must_use]
    pub fn of(area: ExportArea, pixels_per_cell: PixelsPerCell) -> Self {
        Self {
            width: pixel_side(area.columns(), pixels_per_cell),
            height: pixel_side(area.rows(), pixels_per_cell),
        }
    }

    /// Bytes da imagem aberta em RGBA.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::export::ImageSize;
    ///
    /// assert_eq!(ImageSize { width: 2, height: 3 }.memory_bytes(), 24);
    /// ```
    #[must_use]
    pub fn memory_bytes(self) -> u64 {
        let pixels = u64::from(self.width) * u64::from(self.height);
        pixels.saturating_mul(4)
    }

    /// O limite do formato vence o aviso de imagem grande.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::export::{ImageFormat, ImageSize, SizeVerdict};
    ///
    /// let size = ImageSize { width: 16_384, height: 100 };
    /// let refused = SizeVerdict::OverFormat { max_side: 16_383 };
    /// assert_eq!(size.verdict(ImageFormat::WebpLossless), refused);
    /// ```
    #[must_use]
    pub fn verdict(self, format: ImageFormat) -> SizeVerdict {
        let longest = self.width.max(self.height);
        match max_side(format) {
            Some(max_side) if longest > max_side => SizeVerdict::OverFormat { max_side },
            _ if longest > LARGE_SIDE || self.memory_bytes() > LARGE_BYTES => SizeVerdict::Large,
            _ => SizeVerdict::Fits,
        }
    }
}

fn pixel_side(cells: u32, pixels_per_cell: PixelsPerCell) -> u32 {
    let side = (f64::from(cells) * f64::from(pixels_per_cell.get())).round();
    #[expect(
        clippy::as_conversions,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "1..=1000 células a 10..=400 px dão um inteiro em 10..=400_000"
    )]
    let side = side as u32;
    side
}

/// O maior lado que o formato grava; o PNG não tem um que o mapa alcance.
const fn max_side(format: ImageFormat) -> Option<u32> {
    match format {
        ImageFormat::Png => None,
        ImageFormat::Jpeg { .. } => Some(JPEG_MAX_SIDE),
        ImageFormat::Webp { .. } | ImageFormat::WebpLossless => Some(WEBP_MAX_SIDE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::Quality;
    use crate::geometry::CellCoord;

    const WEBP: ImageFormat = ImageFormat::Webp {
        quality: Quality::DEFAULT,
    };
    const JPEG: ImageFormat = ImageFormat::Jpeg {
        quality: Quality::DEFAULT,
    };

    fn verdict(width: u32, height: u32, format: ImageFormat) -> SizeVerdict {
        ImageSize { width, height }.verdict(format)
    }

    #[test]
    fn side_of_16384_pixels_fits_and_16385_is_large() {
        assert_eq!(verdict(16_384, 70, ImageFormat::Png), SizeVerdict::Fits);
        assert_eq!(verdict(16_385, 70, ImageFormat::Png), SizeVerdict::Large);
        assert_eq!(verdict(70, 16_385, ImageFormat::Png), SizeVerdict::Large);
    }

    #[test]
    fn image_of_exactly_1_gib_fits_and_one_row_more_is_large() {
        let exact = ImageSize {
            width: 16_384,
            height: 16_384,
        };
        assert_eq!(exact.memory_bytes(), 1 << 30);
        assert_eq!(exact.verdict(ImageFormat::Png), SizeVerdict::Fits);
        assert_eq!(
            verdict(16_384, 16_385, ImageFormat::Png),
            SizeVerdict::Large
        );
    }

    #[test]
    fn webp_side_of_16383_fits_and_16384_is_over_the_format() {
        let over = SizeVerdict::OverFormat { max_side: 16_383 };
        for format in [WEBP, ImageFormat::WebpLossless] {
            assert_eq!(verdict(16_383, 70, format), SizeVerdict::Fits);
            assert_eq!(verdict(16_384, 70, format), over);
            assert_eq!(verdict(70, 16_384, format), over);
        }
    }

    #[test]
    fn jpeg_side_of_65535_is_large_and_65536_is_over_the_format() {
        assert_eq!(verdict(65_535, 70, JPEG), SizeVerdict::Large);
        let over = SizeVerdict::OverFormat { max_side: 65_535 };
        assert_eq!(verdict(65_536, 70, JPEG), over);
    }

    #[test]
    fn png_of_100000_pixels_is_large_and_never_over_the_format() {
        assert_eq!(
            verdict(100_000, 100_000, ImageFormat::Png),
            SizeVerdict::Large
        );
    }

    #[test]
    fn largest_area_at_400_pixels_per_cell_does_not_overflow_the_count() {
        let area = ExportArea::new(CellCoord::new(0, 0), 1000, 1000).unwrap();
        let size = ImageSize::of(area, PixelsPerCell::new(400.0).unwrap());
        assert_eq!((size.width, size.height), (400_000, 400_000));
        assert_eq!(size.memory_bytes(), 640_000_000_000);
    }

    #[test]
    fn fractional_pixels_per_cell_round_to_the_nearest_pixel() {
        let area = ExportArea::new(CellCoord::new(0, 0), 3, 1).unwrap();
        let size = ImageSize::of(area, PixelsPerCell::new(55.5).unwrap());
        assert_eq!((size.width, size.height), (167, 56));
    }
}
