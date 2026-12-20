//! A imagem pequena de um mapa, para as miniaturas e o minimapa: o mesmo
//! recorte e o mesmo desenho da exportação, reduzidos ladrilho a ladrilho.

use super::encode::encode;
use super::{AreaChoice, ExportError, ExportOptions, ImageFormat, ImageSize};
use super::{export_region, view_of};
use crate::document::{ExportArea, LayerId, MapDocument};
use crate::geometry::PixelsPerCell;
use crate::render::{AssetCache, RenderAssets};

mod reduce;

use reduce::reduced;

/// O que entra na imagem pequena e o maior lado que ela pode ter.
///
/// # Examples
///
/// Ver [`render_preview`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewRequest {
    /// As camadas que saem.
    pub layers: Vec<LayerId>,
    /// Desenhar o grid do mapa.
    pub grid: bool,
    /// Escurecer e iluminar pela cena de luz do mapa.
    pub lighting: bool,
    /// De onde vem o recorte.
    pub area: AreaChoice,
    /// Maior lado da imagem, em pixels; 0 vale 1.
    pub max_side: u16,
}

impl PreviewRequest {
    fn export_options(&self) -> ExportOptions {
        ExportOptions {
            format: ImageFormat::Png,
            pixels_per_cell: PixelsPerCell::DEFAULT,
            layers: self.layers.clone(),
            grid: self.grid,
            lighting: self.lighting,
            token_layers: Vec::new(),
            area: self.area,
        }
    }
}

/// A imagem pequena pronta.
///
/// # Examples
///
/// Ver [`render_preview`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    /// O arquivo PNG.
    pub png: Vec<u8>,
    /// Largura em pixels.
    pub width: u32,
    /// Altura em pixels.
    pub height: u32,
    /// O pedaço do mundo que a imagem cobre.
    pub area: ExportArea,
}

/// Desenha o mapa numa imagem de no máximo `max_side` de lado. O recorte é o de
/// [`export_region`]; a escala fica nos 10..=400 px por célula do render e o que
/// ainda passar de `max_side` é reduzido por média.
///
/// # Errors
///
/// [`ExportError`] sem o que recortar (`Region`) ou se a imagem não se desenha
/// ou não se codifica.
///
/// # Examples
///
/// ```
/// use daidalos_core::commands::EditCommand;
/// use daidalos_core::document::{
///     AreaFill, Color, DocumentName, LayerId, MapDocument, ObjectRef, Paint, ShapeId, TextureRef,
/// };
/// use daidalos_core::export::{AreaChoice, PreviewRequest, render_preview};
/// use daidalos_core::geometry::{ShapeGeometry, WorldPoint, WorldRect};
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
/// let mut map = MapDocument::new(DocumentName::new("Taverna")?);
/// let corners = WorldRect::from_corners(WorldPoint::new(0.0, 0.0)?, WorldPoint::new(28.0, 18.0)?);
/// let floor = AreaFill::new(
///     ShapeId::from_uuid(uuid::Uuid::from_u128(1)),
///     ShapeGeometry::rect(corners)?,
///     Some(Paint::Solid(Color::rgb(80, 60, 40))),
///     None,
/// );
/// EditCommand::AddShape { layer: LayerId::FIRST, shape: floor }.apply(&mut map)?;
/// let request = PreviewRequest {
///     layers: vec![LayerId::FIRST],
///     grid: true,
///     lighting: true,
///     area: AreaChoice::Content,
///     max_side: 400,
/// };
/// let preview = render_preview(&map, &request, &NoImages)?;
/// assert_eq!((preview.width, preview.height), (400, 267));
/// assert!(preview.png.starts_with(b"\x89PNG"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn render_preview(
    map: &MapDocument,
    request: &PreviewRequest,
    assets: &impl RenderAssets,
) -> Result<Preview, ExportError> {
    let mut options = request.export_options();
    let area = export_region(map, &options)?;
    options.pixels_per_cell = fitting_scale(area, request.max_side);
    let view = view_of(map, &options, area);
    let full = ImageSize::of(area, options.pixels_per_cell);
    let size = shrunk(full, request.max_side);
    let picture = reduced(&view, &mut AssetCache::new(assets), full, size)?;
    let mut png = Vec::new();
    encode(&picture, ImageFormat::Png, &mut png)?;
    Ok(Preview {
        png,
        width: size.width,
        height: size.height,
        area,
    })
}

/// A escala em que o maior lado da área dá `max_side`, presa na faixa do render.
fn fitting_scale(area: ExportArea, max_side: u16) -> PixelsPerCell {
    let cells = area.columns().max(area.rows());
    let cells = u16::try_from(cells).unwrap_or(u16::MAX);
    PixelsPerCell::clamped(f32::from(max_side) / f32::from(cells))
}

/// `full` encolhida, na proporção, até caber em `max_side`.
fn shrunk(full: ImageSize, max_side: u16) -> ImageSize {
    let limit = u32::from(max_side).max(1);
    let longest = full.width.max(full.height);
    if longest <= limit {
        return full;
    }
    let side = |side: u32| {
        let scaled = u64::from(side) * u64::from(limit) + u64::from(longest / 2);
        let scaled = u32::try_from(scaled / u64::from(longest)).unwrap_or(limit);
        scaled.max(1)
    };
    ImageSize {
        width: side(full.width),
        height: side(full.height),
    }
}

#[cfg(test)]
mod tests;
