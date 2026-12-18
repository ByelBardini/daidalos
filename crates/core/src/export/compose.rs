//! A imagem inteira em RGB, montada em faixas desenhadas pelo `render`.

use super::{ExportError, ExportProgress, Flow, ImageSize};
use crate::render::{AssetCache, RenderView, TileRect, render_tile};

/// Altura de cada faixa desenhada.
pub(super) const STRIP_HEIGHT: u32 = 512;
/// Quanto do andamento é do desenho; o resto é da codificação.
const DRAWN_PERCENT: u64 = 90;

/// Os pixels da imagem final, em RGB: o fundo é opaco.
pub(super) struct Picture {
    pub(super) size: ImageSize,
    pub(super) rgb: Vec<u8>,
}

/// Desenha `view` faixa a faixa, avisando o andamento depois de cada uma.
pub(super) fn compose(
    view: &RenderView<'_>,
    assets: &mut AssetCache<'_>,
    size: ImageSize,
    progress: &mut impl ExportProgress,
) -> Result<Picture, ExportError> {
    let mut rgb = reserved(size)?;
    for strip in 0..size.height.div_ceil(STRIP_HEIGHT) {
        let rect = strip_rect(strip, size);
        append_rgb(&mut rgb, render_tile(view, assets, rect)?.rgba());
        let drawn = percent_drawn(rect.y + rect.height, size.height);
        if progress.report(drawn) == Flow::Cancel {
            return Err(ExportError::Cancelled);
        }
    }
    Ok(Picture { size, rgb })
}

pub(super) fn strip_rect(strip: u32, size: ImageSize) -> TileRect {
    let y = strip * STRIP_HEIGHT;
    TileRect {
        x: 0,
        y,
        width: size.width,
        height: STRIP_HEIGHT.min(size.height - y),
    }
}

pub(super) fn append_rgb(rgb: &mut Vec<u8>, rgba: &[u8]) {
    for pixel in rgba.as_chunks::<4>().0 {
        rgb.extend_from_slice(&pixel[..3]);
    }
}

/// De 0 a 90, conforme as linhas já desenhadas.
pub(super) fn percent_drawn(rows: u32, height: u32) -> u8 {
    let percent = u64::from(rows) * DRAWN_PERCENT / u64::from(height);
    u8::try_from(percent).unwrap_or(u8::MAX)
}

/// O buffer RGB de `size`, vazio e já reservado: faltar memória é erro, não
/// queda do app.
pub(super) fn reserved(size: ImageSize) -> Result<Vec<u8>, ExportError> {
    let pixels = u64::from(size.width) * u64::from(size.height);
    let bytes = pixels.saturating_mul(3);
    let refused = ExportError::OutOfMemory { bytes };
    let Ok(length) = usize::try_from(bytes) else {
        return Err(refused);
    };
    let mut rgb = Vec::new();
    match rgb.try_reserve_exact(length) {
        Ok(()) => Ok(rgb),
        Err(_) => Err(refused),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffer_is_reserved_for_three_bytes_per_pixel() {
        let size = ImageSize {
            width: 100,
            height: 7,
        };
        assert!(reserved(size).unwrap().capacity() >= 2_100);
    }

    #[test]
    fn image_that_does_not_fit_in_memory_is_refused_with_its_bytes() {
        let size = ImageSize {
            width: u32::MAX,
            height: u32::MAX,
        };
        let bytes = u64::from(u32::MAX) * u64::from(u32::MAX);
        let error = reserved(size).unwrap_err();
        assert!(
            matches!(error, ExportError::OutOfMemory { bytes: found } if found == bytes.saturating_mul(3)),
            "{error:?}"
        );
    }
}
