//! A exportação do mapa em imagem: as opções escolhidas, o pedaço do mundo que
//! vira imagem, o tamanho dela e o arquivo PNG, JPG ou WebP.

use std::io::{self, Write};

use thiserror::Error;

use crate::document::{ExportArea, MapDocument};
use crate::render::{AssetCache, RenderAssets, RenderError, RenderView, render_report};

mod compose;
mod encode;
mod inspection;
mod lorkarium;
mod master;
mod options;
mod preview;
mod progress;
mod region;
mod size;

use compose::compose;
use encode::encode;
pub use inspection::{InspectionRequest, render_inspection};
pub use lorkarium::{LorkariumError, LorkariumSummary, export_lorkarium, lorkarium_summary};
pub use master::{export_master_image, master_image_size};
pub use options::{AreaChoice, ExportOptions, ImageFormat, Quality, QualityError};
pub use preview::{Preview, PreviewRequest, render_preview};
pub use progress::{ExportProgress, Flow};
pub(crate) use region::BLUR_REACH;
pub use region::{RegionError, export_region};
pub use size::{ImageSize, SizeVerdict};

/// O que a exportação feita deixou de fora.
///
/// # Examples
///
/// Ver [`export_image`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ExportReport {
    /// Objetos da imagem sem arquivo que se leia.
    pub missing_objects: u32,
}

/// Por que a imagem não saiu.
///
/// # Examples
///
/// ```
/// use daidalos_core::export::ExportError;
///
/// let error = ExportError::OutOfMemory { bytes: 3_000 };
/// assert!(error.to_string().contains("3000 bytes"));
/// ```
#[derive(Debug, Error)]
pub enum ExportError {
    /// Não há o que recortar.
    #[error(transparent)]
    Region(#[from] RegionError),
    /// Passa do maior lado que o formato grava.
    #[error("image sides must be <= {max_side} px for this format, got {width} × {height}")]
    OverFormat {
        /// Largura pedida.
        width: u32,
        /// Altura pedida.
        height: u32,
        /// O maior lado do formato.
        max_side: u32,
    },
    /// A memória da imagem não pôde ser reservada.
    #[error("image must fit in memory, got {bytes} bytes the system could not give")]
    OutOfMemory {
        /// Bytes pedidos.
        bytes: u64,
    },
    /// Uma faixa que não se desenha.
    #[error(transparent)]
    Render(#[from] RenderError),
    /// Quem acompanhava pediu para parar.
    #[error("export was cancelled before anything was written")]
    Cancelled,
    /// O codificador recusou a imagem.
    #[error("image encoder must accept the picture, got: {reason}")]
    Encode {
        /// O que o codificador disse.
        reason: String,
    },
    /// O destino não aceitou a escrita; o [`io::ErrorKind`] vem junto.
    #[error("could not write the exported image: {0}")]
    Write(#[from] io::Error),
}

/// Gera a imagem do mapa e a escreve em `destination`.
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
///     AreaFill, Color, DocumentName, LayerId, MapDocument, ObjectRef, Paint, ShapeId, TextureRef,
/// };
/// use daidalos_core::export::{
///     AreaChoice, ExportOptions, ExportProgress, Flow, ImageFormat, export_image,
/// };
/// use daidalos_core::geometry::{PixelsPerCell, ShapeGeometry, WorldPoint, WorldRect};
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
/// let corners = WorldRect::from_corners(WorldPoint::new(0.0, 0.0)?, WorldPoint::new(2.0, 1.0)?);
/// let floor = AreaFill::new(
///     ShapeId::from_uuid(uuid::Uuid::from_u128(1)),
///     ShapeGeometry::rect(corners)?,
///     Some(Paint::Solid(Color::rgb(80, 60, 40))),
///     None,
/// );
/// EditCommand::AddShape { layer: LayerId::FIRST, shape: floor }.apply(&mut map)?;
/// let options = ExportOptions {
///     format: ImageFormat::Png,
///     pixels_per_cell: PixelsPerCell::DEFAULT,
///     layers: vec![LayerId::FIRST],
///     grid: true,
///     lighting: true,
///     token_layers: Vec::new(),
///     area: AreaChoice::Content,
/// };
/// let mut file = Vec::new();
/// let report = export_image(&map, &options, &NoImages, &mut Silent, &mut file)?;
/// assert_eq!(report.missing_objects, 0);
/// assert!(file.starts_with(b"\x89PNG"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[expect(
    clippy::too_many_arguments,
    reason = "mapa, escolhas, imagens, andamento e destino são portas distintas"
)]
pub fn export_image(
    map: &MapDocument,
    options: &ExportOptions,
    assets: &impl RenderAssets,
    progress: &mut impl ExportProgress,
    destination: &mut impl Write,
) -> Result<ExportReport, ExportError> {
    let (view, size) = planned(map, options)?;
    let mut cache = AssetCache::new(assets);
    let picture = compose(&view, &mut cache, size, progress)?;
    let missing_objects = render_report(&view, &mut cache).missing_objects;
    encode(&picture, options.format, destination)?;
    progress.report(100);
    Ok(ExportReport { missing_objects })
}

/// A imagem que `options` pede de `map`, ou por que ela não cabe no formato.
fn planned<'a>(
    map: &'a MapDocument,
    options: &'a ExportOptions,
) -> Result<(RenderView<'a>, ImageSize), ExportError> {
    let area = export_region(map, options)?;
    let size = ImageSize::of(area, options.pixels_per_cell);
    refuse_over_format(size, options.format)?;
    Ok((view_of(map, options, area), size))
}

fn view_of<'a>(
    map: &'a MapDocument,
    options: &'a ExportOptions,
    area: ExportArea,
) -> RenderView<'a> {
    RenderView {
        document: map,
        area,
        pixels_per_cell: options.pixels_per_cell,
        layers: &options.layers,
        unstamped: &[],
        grid: options.grid,
        lighting: options.lighting,
    }
}

fn refuse_over_format(size: ImageSize, format: ImageFormat) -> Result<(), ExportError> {
    let SizeVerdict::OverFormat { max_side } = size.verdict(format) else {
        return Ok(());
    };
    Err(ExportError::OverFormat {
        width: size.width,
        height: size.height,
        max_side,
    })
}

/// O PNG opaco dos pixels RGBA que o `render` monta: o codificador mora aqui.
pub(crate) fn opaque_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, ExportError> {
    let size = ImageSize { width, height };
    let mut rgb = compose::reserved(size)?;
    compose::append_rgb(&mut rgb, rgba);
    let mut png = Vec::new();
    encode(&compose::Picture { size, rgb }, ImageFormat::Png, &mut png)?;
    Ok(png)
}

#[cfg(test)]
mod tests;
