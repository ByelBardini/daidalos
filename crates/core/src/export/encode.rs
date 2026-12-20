//! A imagem pronta em PNG, JPG ou WebP. O único lugar, com `texture/`, que
//! importa o `image`, e o único que importa o `webp`.

use std::io::{self, BufWriter, Write};

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder, ImageError};

use super::compose::Picture;
use super::{ExportError, ImageFormat, ImageSize, Quality};

/// No WebP sem perdas a "qualidade" é o esforço da compressão; o padrão da lib.
const LOSSLESS_EFFORT: f32 = 75.0;
/// Macroblocos de 16 × 16 px (8192 × 8192 px) acima dos quais o WebP com perdas
/// sai com um segmento só. O mapa de segmentos vai na partição 0 do VP8, que
/// para em 512 KiB, e a libwebp o subestima: `PARTITION0_OVERFLOW`.
const SEGMENT_MAP_MACROBLOCKS: u64 = 1 << 18;

/// Escreve `picture` em `destination` no formato pedido e esvazia o buffer.
pub(super) fn encode(
    picture: &Picture,
    format: ImageFormat,
    destination: &mut impl Write,
) -> Result<(), ExportError> {
    let mut kept = Kept {
        destination,
        refusal: None,
    };
    let written = write_format(picture, format, &mut BufWriter::new(&mut kept));
    match kept.refusal {
        Some(cause) => Err(ExportError::Write(cause)),
        None => written,
    }
}

/// O destino, guardando o erro que ele deu: o codificador de PNG devolve outro
/// no lugar, sem o [`io::ErrorKind`] que diz ao app se o disco encheu.
struct Kept<'a, W> {
    destination: &'a mut W,
    refusal: Option<io::Error>,
}

impl<W: Write> Kept<'_, W> {
    fn keep<T>(&mut self, result: io::Result<T>) -> io::Result<T> {
        result.map_err(|error| {
            if error.kind() == io::ErrorKind::Interrupted {
                return error;
            }
            let copy = io::Error::new(error.kind(), error.to_string());
            self.refusal.get_or_insert(error);
            copy
        })
    }
}

impl<W: Write> Write for Kept<'_, W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let result = self.destination.write(bytes);
        self.keep(result)
    }

    fn flush(&mut self) -> io::Result<()> {
        let result = self.destination.flush();
        self.keep(result)
    }
}

fn write_format(
    picture: &Picture,
    format: ImageFormat,
    file: &mut impl Write,
) -> Result<(), ExportError> {
    match format {
        ImageFormat::Png => image_file(picture, PngEncoder::new(&mut *file))?,
        ImageFormat::Jpeg { quality } => image_file(picture, jpeg(&mut *file, quality))?,
        ImageFormat::Webp { quality } => {
            webp_file(picture, false, f32::from(quality.get()), file)?;
        }
        ImageFormat::WebpLossless => webp_file(picture, true, LOSSLESS_EFFORT, file)?,
    }
    file.flush()?;
    Ok(())
}

fn jpeg<W: Write>(file: W, quality: Quality) -> JpegEncoder<W> {
    JpegEncoder::new_with_quality(file, quality.get())
}

/// PNG e JPG, pelo `image`: o erro do destino sobe como veio.
fn image_file(picture: &Picture, encoder: impl ImageEncoder) -> Result<(), ExportError> {
    let size = picture.size;
    let color = ExtendedColorType::Rgb8;
    let written = encoder.write_image(&picture.rgb, size.width, size.height, color);
    written.map_err(|error| match error {
        ImageError::IoError(cause) => ExportError::Write(cause),
        other => ExportError::Encode {
            reason: other.to_string(),
        },
    })
}

/// O `webp` devolve o arquivo pronto na memória; a escrita é à parte.
fn webp_file(
    picture: &Picture,
    lossless: bool,
    quality: f32,
    file: &mut impl Write,
) -> Result<(), ExportError> {
    let size = picture.size;
    let encoder = webp::Encoder::from_rgb(&picture.rgb, size.width, size.height);
    let config = webp_config(size, lossless, quality)?;
    let result = encoder.encode_advanced(&config);
    let bytes = result.map_err(|error| ExportError::Encode {
        reason: format!("{error:?}"),
    })?;
    file.write_all(&bytes)?;
    Ok(())
}

/// O WebP com transparência de uma imagem RGBA.
pub(super) fn encode_rgba_webp(
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Result<Vec<u8>, ExportError> {
    let config = webp_config(
        ImageSize { width, height },
        false,
        f32::from(Quality::DEFAULT.get()),
    )?;
    let encoded = webp::Encoder::from_rgba(rgba, width, height).encode_advanced(&config);
    encoded
        .map(|bytes| bytes.to_vec())
        .map_err(|error| ExportError::Encode {
            reason: format!("{error:?}"),
        })
}

/// Os ajustes da libwebp: os do `encode_simple` do crate e, na imagem grande
/// com perdas, um segmento só.
fn webp_config(
    size: ImageSize,
    lossless: bool,
    quality: f32,
) -> Result<webp::WebPConfig, ExportError> {
    let mut config = webp::WebPConfig::new().map_err(|()| ExportError::Encode {
        reason: "libwebp must give its default settings, got a version mismatch".to_owned(),
    })?;
    config.lossless = i32::from(lossless);
    config.alpha_compression = i32::from(!lossless);
    config.quality = quality;
    if !lossless && macroblocks(size) > SEGMENT_MAP_MACROBLOCKS {
        config.segments = 1;
    }
    Ok(config)
}

fn macroblocks(size: ImageSize) -> u64 {
    u64::from(size.width.div_ceil(16)) * u64::from(size.height.div_ceil(16))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segments(width: u32, height: u32, lossless: bool) -> i32 {
        let size = ImageSize { width, height };
        webp_config(size, lossless, 90.0).unwrap().segments
    }

    /// Chão claro com ruído fino e o grid escuro a cada 70 px.
    fn grained_floor(side: u32) -> Picture {
        let mut state = 0x9E37_79B9_u32;
        let mut rgb = Vec::new();
        for (x, y) in (0..side).flat_map(|y| (0..side).map(move |x| (x, y))) {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            let base: u8 = if x % 70 == 0 || y % 70 == 0 { 40 } else { 120 };
            let shade = base + state.to_le_bytes()[0] % 40;
            rgb.extend([shade, shade - 10, shade - 24]);
        }
        Picture {
            size: ImageSize {
                width: side,
                height: side,
            },
            rgb,
        }
    }

    // Regression: VP8_ENC_ERROR_PARTITION0_OVERFLOW no WebP com perdas de um
    // mapa de 200 × 200 células a 70 px (medida de 2026-12-14).
    #[test]
    fn large_lossy_webp_drops_the_segment_map() {
        assert_eq!(segments(14_000, 14_000, false), 1);
        assert_eq!(segments(16_383, 16_383, false), 1);
        assert_eq!(segments(8_208, 8_192, false), 1);
    }

    #[test]
    fn smaller_or_lossless_webp_keeps_the_default_segments() {
        assert_eq!(segments(8_192, 8_192, false), 4);
        assert_eq!(segments(500, 400, false), 4);
        assert_eq!(segments(14_000, 14_000, true), 4);
    }

    #[test]
    #[ignore = "codifica 14.000 × 14.000 px (minutos): cargo test -p daidalos-core --release --lib export::encode -- --ignored"]
    fn lossy_webp_of_14000_px_is_encoded() {
        let format = ImageFormat::Webp {
            quality: Quality::DEFAULT,
        };
        let result = encode(&grained_floor(14_000), format, &mut io::sink());
        assert!(result.is_ok(), "{result:?}");
    }
}
