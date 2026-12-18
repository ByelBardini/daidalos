//! Os pixels da imagem do mestre, em faixas: o mapa com os pinos à esquerda e
//! no alto, a legenda à direita, pergaminho no resto.

use super::legend::{PARCHMENT, Sheet};
use crate::export::compose::{Picture, append_rgb, percent_drawn, reserved, strip_rect};
use crate::export::{ExportError, ExportProgress, Flow};
use crate::render::{
    AssetCache, RenderError, RenderView, Tile, TileRect, Typeface, blank_tile, paste, render_tile,
    stamp,
};

pub(super) fn compose_sheet(
    view: &RenderView<'_>,
    assets: &mut AssetCache<'_>,
    (sheet, face): (&Sheet, &Typeface),
    progress: &mut impl ExportProgress,
) -> Result<Picture, ExportError> {
    let size = sheet.size;
    let mut rgb = reserved(size)?;
    for strip in 0..size.height.div_ceil(crate::export::compose::STRIP_HEIGHT) {
        let rect = strip_rect(strip, size);
        append_rgb(
            &mut rgb,
            sheet_tile(view, assets, (sheet, face), rect)?.rgba(),
        );
        let drawn = percent_drawn(rect.y + rect.height, size.height);
        if progress.report(drawn) == Flow::Cancel {
            return Err(ExportError::Cancelled);
        }
    }
    Ok(Picture { size, rgb })
}

fn sheet_tile(
    view: &RenderView<'_>,
    assets: &mut AssetCache<'_>,
    (sheet, face): (&Sheet, &Typeface),
    rect: TileRect,
) -> Result<Tile, RenderError> {
    let mut tile = blank_tile(rect, PARCHMENT)?;
    if let Some(map_rect) = map_rows(sheet, rect) {
        // Os pinos são desenhados no ladrilho do mapa: o que passa da borda
        // dele não invade a legenda.
        let mut drawn = render_tile(view, assets, map_rect)?;
        stamp(&mut drawn, map_rect, face, &sheet.pins);
        paste(&mut tile, &drawn);
    }
    stamp(&mut tile, rect, face, &sheet.legend);
    Ok(tile)
}

/// As linhas do mapa que caem em `rect`; `None` abaixo dele.
fn map_rows(sheet: &Sheet, rect: TileRect) -> Option<TileRect> {
    let rows = sheet.map.height.checked_sub(rect.y)?.min(rect.height);
    (rows > 0).then_some(TileRect {
        width: sheet.map.width,
        height: rows,
        ..rect
    })
}
