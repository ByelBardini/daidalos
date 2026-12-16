use std::fmt::Write;
use std::io::Cursor;

use image::{ImageFormat, ImageReader};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::document::{Color, ContentHash, TextureError};

/// Maior arquivo de textura aceito, em bytes (4 MB).
pub const MAX_TEXTURE_BYTES: usize = 4 * 1024 * 1024;

/// Maior lado da imagem de uma textura, em pixels.
pub const MAX_TEXTURE_SIDE: u32 = 2048;

/// Imagem de textura validada: o que o documento e o cache precisam saber dela.
///
/// # Examples
///
/// ```
/// use daidalos_core::texture::check_texture_image;
///
/// assert!(check_texture_image(b"nao sou imagem").is_err());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextureImage {
    /// Hash sha-256 dos bytes do arquivo, como chegaram.
    pub hash: ContentHash,
    /// Largura em pixels.
    pub width: u32,
    /// Altura em pixels.
    pub height: u32,
    /// Cor média dos pixels, usada onde a imagem ainda não carregou.
    pub average: Color,
}

/// Arquivo de textura recusado, citando o valor e a regra.
///
/// # Examples
///
/// ```
/// use daidalos_core::texture::{TextureImageError, check_texture_image};
///
/// assert_eq!(
///     check_texture_image(b"GIF89a"),
///     Err(TextureImageError::UnsupportedFormat)
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Error)]
pub enum TextureImageError {
    /// Arquivo maior que [`MAX_TEXTURE_BYTES`].
    #[error("texture file must be at most {MAX_TEXTURE_BYTES} bytes, got {len}")]
    TooManyBytes {
        /// Tamanho recebido em bytes.
        len: usize,
    },
    /// Formato que não é PNG, WebP nem JPEG.
    #[error("texture file must be PNG, WebP or JPEG")]
    UnsupportedFormat,
    /// Algum lado acima de [`MAX_TEXTURE_SIDE`].
    #[error(
        "texture image must be at most {MAX_TEXTURE_SIDE} x {MAX_TEXTURE_SIDE} px, got {width} x {height}"
    )]
    TooLarge {
        /// Largura recebida.
        width: u32,
        /// Altura recebida.
        height: u32,
    },
    /// Imagem sem pixels (lado zero).
    #[error("texture image must have at least 1 x 1 px, got {width} x {height}")]
    Empty {
        /// Largura recebida.
        width: u32,
        /// Altura recebida.
        height: u32,
    },
    /// Arquivo corrompido ou truncado.
    #[error("texture file of {len} bytes could not be decoded: {reason}")]
    Decode {
        /// Tamanho recebido em bytes.
        len: usize,
        /// Motivo dado pelo decodificador.
        reason: String,
    },
    /// Hash recusado (não acontece com sha-256, mas o tipo o exige).
    #[error(transparent)]
    Hash(#[from] TextureError),
}

/// Valida os bytes de uma textura e devolve hash, dimensões e cor média.
///
/// # Errors
///
/// [`TextureImageError`] citando o valor: tamanho do arquivo, formato,
/// dimensões ou falha de decodificação. O tamanho é checado antes de decodificar.
///
/// # Examples
///
/// ```
/// use daidalos_core::texture::{TextureImageError, check_texture_image};
///
/// assert_eq!(
///     check_texture_image(&[]),
///     Err(TextureImageError::UnsupportedFormat)
/// );
/// ```
pub fn check_texture_image(bytes: &[u8]) -> Result<TextureImage, TextureImageError> {
    if bytes.len() > MAX_TEXTURE_BYTES {
        return Err(TextureImageError::TooManyBytes { len: bytes.len() });
    }
    let format = accepted_format(bytes)?;
    let (width, height) = read_dimensions(bytes, format)?;
    let pixels = decode_rgb(bytes, format)?;
    Ok(TextureImage {
        hash: hash_of(bytes)?,
        width,
        height,
        average: average_color(&pixels),
    })
}

pub(super) fn accepted_format(bytes: &[u8]) -> Result<ImageFormat, TextureImageError> {
    match image::guess_format(bytes) {
        Ok(format @ (ImageFormat::Png | ImageFormat::WebP | ImageFormat::Jpeg)) => Ok(format),
        _ => Err(TextureImageError::UnsupportedFormat),
    }
}

pub(super) fn decode_failure(bytes: &[u8], reason: &image::ImageError) -> TextureImageError {
    TextureImageError::Decode {
        len: bytes.len(),
        reason: reason.to_string(),
    }
}

fn read_dimensions(bytes: &[u8], format: ImageFormat) -> Result<(u32, u32), TextureImageError> {
    let (width, height) = header_dimensions(bytes, format)?;
    if width > MAX_TEXTURE_SIDE || height > MAX_TEXTURE_SIDE {
        return Err(TextureImageError::TooLarge { width, height });
    }
    Ok((width, height))
}

/// Dimensões declaradas no cabeçalho, sem decodificar os pixels e sem teto de lado.
pub(super) fn header_dimensions(
    bytes: &[u8],
    format: ImageFormat,
) -> Result<(u32, u32), TextureImageError> {
    let reader = ImageReader::with_format(Cursor::new(bytes), format);
    let (width, height) = reader
        .into_dimensions()
        .map_err(|reason| decode_failure(bytes, &reason))?;
    if width == 0 || height == 0 {
        return Err(TextureImageError::Empty { width, height });
    }
    Ok((width, height))
}

fn decode_rgb(bytes: &[u8], format: ImageFormat) -> Result<image::RgbImage, TextureImageError> {
    let decoded = ImageReader::with_format(Cursor::new(bytes), format)
        .decode()
        .map_err(|reason| decode_failure(bytes, &reason))?;
    Ok(decoded.to_rgb8())
}

fn hash_of(bytes: &[u8]) -> Result<ContentHash, TextureError> {
    let digest = Sha256::digest(bytes);
    let hex = digest.iter().fold(String::new(), |mut hex, byte| {
        // Escrever em `String` não falha.
        let _ = write!(hex, "{byte:02x}");
        hex
    });
    ContentHash::from_hex(&hex)
}

fn average_color(pixels: &image::RgbImage) -> Color {
    let count = u64::from(pixels.width()) * u64::from(pixels.height());
    let mut sums = [0_u64; 3];
    for pixel in pixels.pixels() {
        for (sum, channel) in sums.iter_mut().zip(pixel.0) {
            *sum += u64::from(channel);
        }
    }
    let mean = |sum: u64| u8::try_from((sum + count / 2) / count).unwrap_or(u8::MAX);
    Color::rgb(mean(sums[0]), mean(sums[1]), mean(sums[2]))
}

#[cfg(test)]
mod tests {
    use image::{ImageEncoder, Rgb, RgbImage};

    use super::*;

    fn solid(width: u32, height: u32, rgb: [u8; 3]) -> RgbImage {
        RgbImage::from_pixel(width, height, Rgb(rgb))
    }

    fn png_bytes(image: &RgbImage) -> Vec<u8> {
        let mut out = Vec::new();
        image::codecs::png::PngEncoder::new(&mut out)
            .write_image(
                image.as_raw(),
                image.width(),
                image.height(),
                image::ExtendedColorType::Rgb8,
            )
            .unwrap();
        out
    }

    fn webp_bytes(image: &RgbImage) -> Vec<u8> {
        let mut out = Vec::new();
        image::codecs::webp::WebPEncoder::new_lossless(&mut out)
            .write_image(
                image.as_raw(),
                image.width(),
                image.height(),
                image::ExtendedColorType::Rgb8,
            )
            .unwrap();
        out
    }

    fn jpeg_bytes(image: &RgbImage) -> Vec<u8> {
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 95)
            .write_image(
                image.as_raw(),
                image.width(),
                image.height(),
                image::ExtendedColorType::Rgb8,
            )
            .unwrap();
        out
    }

    const STONE: [u8; 3] = [0x8a, 0x82, 0x73];

    #[test]
    fn png_gives_dimensions_average_and_sha256_of_the_bytes() {
        let bytes = png_bytes(&solid(4, 4, STONE));
        let image = check_texture_image(&bytes).unwrap();
        assert_eq!((image.width, image.height), (4, 4));
        assert_eq!(image.average.to_hex(), "#8a8273");
        assert_eq!(image.hash.as_str(), HAND_WRITTEN_SHA256);
    }

    #[test]
    fn webp_is_accepted_with_exact_average() {
        let image = check_texture_image(&webp_bytes(&solid(3, 2, STONE))).unwrap();
        assert_eq!((image.width, image.height), (3, 2));
        assert_eq!(image.average.to_hex(), "#8a8273");
    }

    #[test]
    fn jpeg_is_accepted_with_average_within_three_per_channel() {
        let image = check_texture_image(&jpeg_bytes(&solid(8, 8, STONE))).unwrap();
        assert_eq!((image.width, image.height), (8, 8));
        let near = |got: u8, want: u8| got.abs_diff(want) <= 3;
        assert!(near(image.average.red(), STONE[0]));
        assert!(near(image.average.green(), STONE[1]));
        assert!(near(image.average.blue(), STONE[2]));
    }

    #[test]
    fn side_limit_is_inclusive_at_2048_and_refuses_2049() {
        let ok = png_bytes(&solid(2048, 2048, STONE));
        assert!(check_texture_image(&ok).is_ok());
        let refused = check_texture_image(&png_bytes(&solid(2049, 1, STONE))).unwrap_err();
        assert_eq!(
            refused.to_string(),
            "texture image must be at most 2048 x 2048 px, got 2049 x 1"
        );
    }

    #[test]
    fn oversized_file_is_refused_before_decoding() {
        let bytes = vec![0_u8; MAX_TEXTURE_BYTES + 1];
        let refused = check_texture_image(&bytes).unwrap_err();
        assert_eq!(
            refused.to_string(),
            "texture file must be at most 4194304 bytes, got 4194305"
        );
    }

    #[test]
    fn non_image_and_gif_are_refused_as_unsupported() {
        for bytes in [
            &b"isto nao e imagem"[..],
            &b"GIF89a\x01\x00\x01\x00"[..],
            &[][..],
        ] {
            let refused = check_texture_image(bytes).unwrap_err();
            assert_eq!(
                refused.to_string(),
                "texture file must be PNG, WebP or JPEG"
            );
        }
    }

    #[test]
    fn truncated_png_cites_the_byte_length() {
        let bytes = png_bytes(&solid(16, 16, STONE));
        let cut = &bytes[..bytes.len() - 20];
        let refused = check_texture_image(cut).unwrap_err();
        let expected = format!("texture file of {} bytes could not be decoded", cut.len());
        assert!(refused.to_string().starts_with(&expected), "{refused}");
    }

    #[test]
    fn same_bytes_give_the_same_texture_image() {
        let bytes = png_bytes(&solid(5, 3, STONE));
        assert_eq!(check_texture_image(&bytes), check_texture_image(&bytes));
    }

    #[test]
    fn average_rounds_to_nearest_over_mixed_pixels() {
        let mut image = solid(2, 1, [0, 0, 0]);
        image.put_pixel(1, 0, Rgb([255, 1, 0]));
        let average = check_texture_image(&png_bytes(&image)).unwrap().average;
        assert_eq!(average.to_hex(), "#800100");
    }

    // sha-256 do PNG de 4 x 4 acima, calculado fora do teste (Get-FileHash).
    const HAND_WRITTEN_SHA256: &str =
        "60d8c2dcf1f206295ed081da17844c20774973e5d3852a367cf5c6a8991ccf75";
}
