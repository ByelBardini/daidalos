use std::io::Cursor;

use image::{DynamicImage, ImageError, ImageFormat, ImageReader, Limits, RgbaImage, imageops};
use thiserror::Error;

use super::image_check::{accepted_format, decode_failure, header_dimensions};
use super::{
    MAX_TEXTURE_BYTES, MAX_TEXTURE_SIDE, TextureImage, TextureImageError, check_texture_image,
};

/// Maior lado, em pixels, de uma imagem que ainda se decodifica para reduzir.
pub const MAX_SOURCE_SIDE: u32 = 16384;

/// Imagem pronta para o cache: bytes que passam no [`check_texture_image`].
///
/// # Examples
///
/// ```
/// use daidalos_core::texture::fit_texture_image;
///
/// assert!(fit_texture_image(b"nao sou imagem").is_err());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FittedImage {
    /// Os bytes recebidos, ou o PNG reduzido.
    pub bytes: Vec<u8>,
    /// O que o [`check_texture_image`] diz de `bytes` (hash incluído).
    pub image: TextureImage,
    /// Largura em pixels do arquivo recebido, antes de reduzir.
    pub original_width: u32,
    /// Altura em pixels do arquivo recebido, antes de reduzir.
    pub original_height: u32,
    /// Se `bytes` é uma cópia reduzida ou recodificada.
    pub reduced: bool,
}

/// Imagem que não se consegue fazer caber, citando o valor e a regra.
///
/// # Examples
///
/// ```
/// use daidalos_core::texture::{FitError, TextureImageError, fit_texture_image};
///
/// assert_eq!(
///     fit_texture_image(b"GIF89a"),
///     Err(FitError::Image(TextureImageError::UnsupportedFormat))
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Error)]
pub enum FitError {
    /// Algum lado acima de [`MAX_SOURCE_SIDE`], lido do cabeçalho.
    #[error(
        "image to reduce must be at most {MAX_SOURCE_SIDE} x {MAX_SOURCE_SIDE} px, got {width} x {height}"
    )]
    SourceTooLarge {
        /// Largura recebida.
        width: u32,
        /// Altura recebida.
        height: u32,
    },
    /// Formato, decodificação ou codificação recusados.
    #[error(transparent)]
    Image(#[from] TextureImageError),
}

/// Devolve os bytes como chegaram se já são uma textura válida; acima de
/// [`super::MAX_TEXTURE_SIDE`] ou de [`super::MAX_TEXTURE_BYTES`], uma cópia em PNG
/// reduzida até caber.
///
/// # Errors
///
/// [`FitError`] citando o valor: lado acima de [`MAX_SOURCE_SIDE`] (antes de
/// decodificar), formato ou falha de decodificação.
///
/// # Examples
///
/// ```
/// use daidalos_core::texture::{FitError, TextureImageError, fit_texture_image};
///
/// assert_eq!(
///     fit_texture_image(&[]),
///     Err(FitError::Image(TextureImageError::UnsupportedFormat))
/// );
/// ```
pub fn fit_texture_image(bytes: &[u8]) -> Result<FittedImage, FitError> {
    let format = accepted_format(bytes)?;
    let (width, height) = header_dimensions(bytes, format)?;
    if width > MAX_SOURCE_SIDE || height > MAX_SOURCE_SIDE {
        return Err(FitError::SourceTooLarge { width, height });
    }
    let fits = width.max(height) <= MAX_TEXTURE_SIDE && bytes.len() <= MAX_TEXTURE_BYTES;
    let fitted_bytes = if fits {
        bytes.to_vec()
    } else {
        reduced_png(bytes, format)?
    };
    Ok(FittedImage {
        image: check_texture_image(&fitted_bytes)?,
        bytes: fitted_bytes,
        original_width: width,
        original_height: height,
        reduced: !fits,
    })
}

fn reduced_png(bytes: &[u8], format: ImageFormat) -> Result<Vec<u8>, TextureImageError> {
    let source = decode_premultiplied(bytes, format)?;
    let mut side = source.width().max(source.height()).min(MAX_TEXTURE_SIDE);
    loop {
        let png = png_at_side(&source, side).map_err(|reason| decode_failure(bytes, &reason))?;
        if png.len() <= MAX_TEXTURE_BYTES || side == 1 {
            return Ok(png);
        }
        side = (side * 3 / 4).max(1);
    }
}

fn decode_premultiplied(bytes: &[u8], format: ImageFormat) -> Result<RgbaImage, TextureImageError> {
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    reader.limits(source_limits());
    let decoded = reader
        .decode()
        .map_err(|reason| decode_failure(bytes, &reason))?;
    let mut pixels = decoded.into_rgba8();
    for pixel in pixels.pixels_mut() {
        let [red, green, blue, alpha] = pixel.0;
        let scaled = |channel: u8| to_channel((u16::from(channel) * u16::from(alpha) + 127) / 255);
        pixel.0 = [scaled(red), scaled(green), scaled(blue), alpha];
    }
    Ok(pixels)
}

/// O teto padrão do `image` (512 MiB) recusaria imagens dentro de [`MAX_SOURCE_SIDE`].
fn source_limits() -> Limits {
    let mut limits = Limits::default();
    let side = u64::from(MAX_SOURCE_SIDE);
    limits.max_alloc = Some(side * side * 4);
    limits
}

fn png_at_side(source: &RgbaImage, side: u32) -> Result<Vec<u8>, ImageError> {
    let (width, height) = scaled_to(source.dimensions(), side);
    let mut pixels = imageops::thumbnail(source, width, height);
    for pixel in pixels.pixels_mut() {
        pixel.0 = unpremultiplied(pixel.0);
    }
    encoded_png(pixels)
}

/// Sem transparência, grava em RGB: o alfa constante custaria resolução até caber em bytes.
fn encoded_png(pixels: RgbaImage) -> Result<Vec<u8>, ImageError> {
    let opaque = pixels.pixels().all(|pixel| pixel.0[3] == u8::MAX);
    let image = DynamicImage::from(pixels);
    let image = if opaque {
        DynamicImage::from(image.into_rgb8())
    } else {
        image
    };
    let mut out = Cursor::new(Vec::new());
    image.write_to(&mut out, ImageFormat::Png)?;
    Ok(out.into_inner())
}

/// Dimensões com o lado maior em `side`, arredondando o outro ao pixel mais próximo.
fn scaled_to((width, height): (u32, u32), side: u32) -> (u32, u32) {
    let long = u64::from(width.max(height));
    let scale = |length: u32| {
        let scaled = (u64::from(length) * u64::from(side) + long / 2) / long;
        u32::try_from(scaled).unwrap_or(side).max(1)
    };
    (scale(width), scale(height))
}

fn unpremultiplied([red, green, blue, alpha]: [u8; 4]) -> [u8; 4] {
    if alpha == 0 {
        return [0; 4];
    }
    let divisor = u16::from(alpha);
    let restored = |channel: u8| to_channel((u16::from(channel) * 255 + divisor / 2) / divisor);
    [restored(red), restored(green), restored(blue), alpha]
}

fn to_channel(value: u16) -> u8 {
    u8::try_from(value).unwrap_or(u8::MAX)
}

#[cfg(test)]
mod tests;
