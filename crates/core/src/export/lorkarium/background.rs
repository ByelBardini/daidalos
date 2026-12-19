//! O fundo do arquivo: o mapa sem grid nem escurid??o, em WebP e base64.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use super::LorkariumError;
use crate::export::compose::{Picture, compose};
use crate::export::encode::encode;
use crate::export::{ExportProgress, ImageFormat, ImageSize, Quality};
use crate::render::{AssetCache, RenderAssets, RenderView, render_report};

/// O maior fundo que o Lorkarium aceita: 20 MiB de imagem.
const HEAVIEST: usize = 20 * 1024 * 1024;

/// O fundo pronto e quantos objetos ficaram sem desenho.
pub(super) struct Background {
    pub(super) data: String,
    pub(super) missing_objects: u32,
}

pub(super) fn background(
    view: &RenderView<'_>,
    assets: &impl RenderAssets,
    progress: &mut impl ExportProgress,
) -> Result<Background, LorkariumError> {
    let mut cache = AssetCache::new(assets);
    let size = ImageSize::of(view.area, view.pixels_per_cell);
    let picture = compose(view, &mut cache, size, progress)?;
    let missing_objects = render_report(view, &mut cache).missing_objects;
    Ok(Background {
        data: STANDARD.encode(webp_of(&picture)?),
        missing_objects,
    })
}

fn webp_of(picture: &Picture) -> Result<Vec<u8>, LorkariumError> {
    let mut webp = Vec::new();
    let format = ImageFormat::Webp {
        quality: Quality::DEFAULT,
    };
    encode(picture, format, &mut webp)?;
    weighed(webp.len())?;
    Ok(webp)
}

fn weighed(bytes: usize) -> Result<(), LorkariumError> {
    if bytes > HEAVIEST {
        return Err(LorkariumError::BackgroundTooHeavy { bytes });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_of_20_mib_passes_and_one_byte_more_is_refused_citing_it() {
        assert!(weighed(20_971_520).is_ok());
        let message = weighed(20_971_521).unwrap_err().to_string();
        assert_eq!(
            message,
            "background image must be <= 20971520 bytes, got 20971521"
        );
    }
}
