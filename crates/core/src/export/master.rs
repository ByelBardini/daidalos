//! A imagem do mestre: o mapa com os pinos numerados das notas e, à direita,
//! a legenda com o texto de cada uma.

use std::io::Write;

use super::encode::encode;
use super::{
    ExportError, ExportOptions, ExportProgress, ExportReport, ImageSize, export_image,
    export_region, refuse_over_format, view_of,
};
use crate::document::{ExportArea, MapDocument, NumberedNote, numbered_notes};
use crate::render::{AssetCache, RenderAssets, Typeface, render_report};

mod compose;
mod legend;

use legend::Sheet;

/// O tamanho, em pixels, da imagem que [`export_master_image`] gera: o do mapa
/// mais a coluna da legenda, ou só o do mapa quando nenhuma nota entra. Não
/// recusa o que passa do formato: quem pergunta lê o [`ImageSize::verdict`].
///
/// # Errors
///
/// [`ExportError::Region`] quando não há o que recortar.
///
/// # Examples
///
/// ```
/// use daidalos_core::commands::EditCommand;
/// use daidalos_core::document::{DocumentName, ExportArea, LayerId, MapDocument};
/// use daidalos_core::export::{AreaChoice, ExportOptions, ImageFormat, master_image_size};
/// use daidalos_core::geometry::{CellCoord, PixelsPerCell};
///
/// let mut map = MapDocument::new(DocumentName::new("Taverna")?);
/// let area = Some(ExportArea::new(CellCoord::new(0, 0), 12, 8)?);
/// EditCommand::SetExportArea { area }.apply(&mut map)?;
/// let options = ExportOptions {
///     format: ImageFormat::Png,
///     pixels_per_cell: PixelsPerCell::DEFAULT,
///     layers: vec![LayerId::FIRST, LayerId::FIFTH],
///     grid: true,
///     lighting: true,
///     token_layers: Vec::new(),
///     area: AreaChoice::Marked,
/// };
/// // Sem notas, não há coluna.
/// assert_eq!(master_image_size(&map, &options)?.width, 840);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn master_image_size(
    map: &MapDocument,
    options: &ExportOptions,
) -> Result<ImageSize, ExportError> {
    let area = export_region(map, options)?;
    let notes = notes_in(map, options, area);
    if notes.is_empty() {
        return Ok(ImageSize::of(area, options.pixels_per_cell));
    }
    Ok(sheet_of(map, options, &Typeface::embedded(), (area, &notes)).size)
}

/// Gera a imagem do mestre e a escreve em `destination`: o mapa de
/// [`export_image`], o pino numerado de cada nota por cima (escuridão e grid
/// inclusive) e a legenda numa coluna à direita. Entram as notas das camadas
/// de `options.layers` que caem na região, com o número de [`numbered_notes`];
/// sem nenhuma, o arquivo é o de [`export_image`].
///
/// # Errors
///
/// [`ExportError`]; até a codificação começar, nada foi escrito.
///
/// # Examples
///
/// ```
/// use daidalos_core::commands::EditCommand;
/// use daidalos_core::document::{
///     DocumentName, ExportArea, LayerId, MapDocument, ObjectRef, TextureRef,
/// };
/// use daidalos_core::export::{
///     AreaChoice, ExportOptions, ExportProgress, Flow, ImageFormat, export_master_image,
/// };
/// use daidalos_core::geometry::{CellCoord, PixelsPerCell};
/// use daidalos_core::render::RenderAssets;
///
/// struct NoImages;
///
/// impl RenderAssets for NoImages {
///     fn texture(&self, _: &TextureRef) -> Option<&[u8]> {
///         None
///     }
///
///     fn object(&self, _: &ObjectRef) -> Option<&[u8]> {
///         None
///     }
/// }
///
/// struct Silent;
///
/// impl ExportProgress for Silent {
///     fn report(&mut self, _: u8) -> Flow {
///         Flow::Continue
///     }
/// }
///
/// let mut map = MapDocument::new(DocumentName::new("Taverna")?);
/// let area = Some(ExportArea::new(CellCoord::new(0, 0), 2, 1)?);
/// EditCommand::SetExportArea { area }.apply(&mut map)?;
/// let options = ExportOptions {
///     format: ImageFormat::Png,
///     pixels_per_cell: PixelsPerCell::DEFAULT,
///     layers: vec![LayerId::FIRST, LayerId::FIFTH],
///     grid: true,
///     lighting: true,
///     token_layers: Vec::new(),
///     area: AreaChoice::Marked,
/// };
/// let mut file = Vec::new();
/// export_master_image(&map, &options, &NoImages, &mut Silent, &mut file)?;
/// assert!(file.starts_with(b"\x89PNG"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[expect(
    clippy::too_many_arguments,
    reason = "mapa, escolhas, imagens, andamento e destino são portas distintas"
)]
pub fn export_master_image(
    map: &MapDocument,
    options: &ExportOptions,
    assets: &impl RenderAssets,
    progress: &mut impl ExportProgress,
    destination: &mut impl Write,
) -> Result<ExportReport, ExportError> {
    let area = export_region(map, options)?;
    let notes = notes_in(map, options, area);
    if notes.is_empty() {
        return export_image(map, options, assets, progress, destination);
    }
    let face = Typeface::embedded();
    let sheet = sheet_of(map, options, &face, (area, &notes));
    refuse_over_format(sheet.size, options.format)?;
    let view = view_of(map, options, area);
    let mut cache = AssetCache::new(assets);
    let picture = compose::compose_sheet(&view, &mut cache, (&sheet, &face), progress)?;
    let missing_objects = render_report(&view, &mut cache).missing_objects;
    encode(&picture, options.format, destination)?;
    progress.report(100);
    Ok(ExportReport { missing_objects })
}

fn notes_in<'a>(
    map: &'a MapDocument,
    options: &ExportOptions,
    area: ExportArea,
) -> Vec<NumberedNote<'a>> {
    let bounds = area.bounds();
    let mut notes = numbered_notes(map);
    notes.retain(|entry| options.layers.contains(&entry.layer));
    notes.retain(|entry| bounds.contains(entry.note.position));
    notes
}

fn sheet_of(
    map: &MapDocument,
    options: &ExportOptions,
    face: &Typeface,
    (area, notes): (ExportArea, &[NumberedNote<'_>]),
) -> Sheet {
    let map_size = ImageSize::of(area, options.pixels_per_cell);
    let pins = legend::map_pins(area, options.pixels_per_cell, notes);
    let layout = legend::Layout::new(face, map_size, options.pixels_per_cell);
    layout.sheet(map.name().as_str(), pins, notes)
}

#[cfg(test)]
mod tests;
