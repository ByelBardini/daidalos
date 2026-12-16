//! Imagem de uma textura enviada pelo usuário: decodifica e valida os bytes de
//! um PNG, WebP ou JPEG sem tocar em arquivo, rede ou relógio.

mod decode;
mod fit;
mod image_check;

pub use fit::{FitError, FittedImage, MAX_SOURCE_SIDE, fit_texture_image};

#[cfg(test)]
pub(crate) use decode::png_of;
pub(crate) use decode::{Bitmap, decode_rgba};

pub use image_check::{
    MAX_TEXTURE_BYTES, MAX_TEXTURE_SIDE, TextureImage, TextureImageError, check_texture_image,
};
