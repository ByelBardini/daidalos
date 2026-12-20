//! O mapa como arquivo `.lkmap`, que o Lorkarium importa: o fundo, o grid, as
//! paredes, portas e janelas e as luzes, em casas a partir do canto da área.

use std::io::Write;

use thiserror::Error;

use super::{ExportError, ExportOptions, ExportProgress, ExportReport, ImageSize, RegionError};
use crate::document::MapDocument;
use crate::geometry::PixelsPerCell;
use crate::render::{AssetCache, RenderAssets, RenderView};

mod background;
mod clip;
mod file;
mod lights;
mod limits;
mod tokens;
mod walls;

use background::background;
use file::LkMap;
use limits::Contents;
use tokens::draw_tokens;

/// O que o `.lkmap` de um mapa vai levar.
///
/// # Examples
///
/// Ver [`lorkarium_summary`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LorkariumSummary {
    /// Largura do grid, em casas.
    pub columns: u32,
    /// Altura do grid, em casas.
    pub rows: u32,
    /// Os pixels por célula do fundo: os pedidos, ou menos para o lado caber.
    pub pixels_per_cell: PixelsPerCell,
    /// O tamanho do fundo.
    pub size: ImageSize,
    /// Itens de parede.
    pub walls: usize,
    /// Itens de porta.
    pub doors: usize,
    /// Itens de janela.
    pub windows: usize,
    /// Luzes.
    pub lights: usize,
    /// Objetos que viram token.
    pub tokens: usize,
    /// Áreas claras, escuras e acesas que não vão no arquivo.
    pub light_areas: usize,
    /// Áreas de escuridão mágica que não vão no arquivo.
    pub magic_darkness: usize,
}

/// Por que o `.lkmap` não saiu.
///
/// # Examples
///
/// ```
/// use daidalos_core::export::LorkariumError;
///
/// let error = LorkariumError::TooManyLights { lights: 101 };
/// assert_eq!(error.to_string(), "lorkarium map must have <= 100 lights, got 101");
/// ```
#[derive(Debug, Error)]
pub enum LorkariumError {
    /// Não há o que recortar.
    #[error(transparent)]
    Region(#[from] RegionError),
    /// Grid maior que o do Lorkarium.
    #[error("lorkarium grid must be 1..=100 by 1..=100 cells, got {columns} × {rows}")]
    TooManyCells {
        /// Colunas pedidas.
        columns: u32,
        /// Linhas pedidas.
        rows: u32,
    },
    /// Paredes, portas e janelas demais.
    #[error("lorkarium map must have <= 500 walls, got {walls}")]
    TooManyWalls {
        /// Itens pedidos.
        walls: usize,
    },
    /// Segmentos demais.
    #[error("lorkarium map must have <= 4000 wall segments, got {segments}")]
    TooManySegments {
        /// Segmentos pedidos.
        segments: usize,
    },
    /// Luzes demais.
    #[error("lorkarium map must have <= 100 lights, got {lights}")]
    TooManyLights {
        /// Luzes pedidas.
        lights: usize,
    },
    /// Tokens demais.
    #[error("lorkarium map must have <= 500 tokens, got {tokens}")]
    TooManyTokens {
        /// Tokens pedidos.
        tokens: usize,
    },
    /// Imagens de token diferentes demais.
    #[error("lorkarium map must have <= 100 token images, got {images}")]
    TooManyTokenImages {
        /// Imagens pedidas.
        images: usize,
    },
    /// Fundo pesado demais.
    #[error("background image must be <= 20971520 bytes, got {bytes}")]
    BackgroundTooHeavy {
        /// Tamanho do WebP.
        bytes: usize,
    },
    /// O desenho do fundo, o cancelamento ou a escrita.
    #[error(transparent)]
    Export(#[from] ExportError),
}

/// Mede o que o `.lkmap` levaria, sem desenhar. `options.format` não conta: o
/// fundo é sempre WebP.
///
/// # Errors
///
/// [`LorkariumError`] sem o que recortar ou acima de um teto do Lorkarium.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{DocumentName, LayerId, MapDocument};
/// use daidalos_core::export::{AreaChoice, ExportOptions, ImageFormat, lorkarium_summary};
/// use daidalos_core::geometry::PixelsPerCell;
///
/// let map = MapDocument::new(DocumentName::new("Taverna")?);
/// let options = ExportOptions {
///     format: ImageFormat::Png,
///     pixels_per_cell: PixelsPerCell::DEFAULT,
///     layers: vec![LayerId::FIRST],
///     grid: true,
///     lighting: true,
///     token_layers: Vec::new(),
///     area: AreaChoice::Content,
/// };
/// assert!(lorkarium_summary(&map, &options).is_err());
/// # Ok::<(), daidalos_core::document::DocumentNameError>(())
/// ```
pub fn lorkarium_summary(
    map: &MapDocument,
    options: &ExportOptions,
) -> Result<LorkariumSummary, LorkariumError> {
    Ok(Contents::of(map, options)?.summary(map, options))
}

/// Grava o `.lkmap` em `destination`. O fundo leva os desenhos das camadas
/// escolhidas com a iluminação do mapa desenhada, sem grid nem notas;
/// `options.grid` só diz se o Lorkarium mostra o grid dele, e `options.lighting`
/// não conta.
///
/// # Errors
///
/// [`LorkariumError`]; até o fundo ficar pronto, nada foi escrito.
///
/// # Examples
///
/// ```
/// use daidalos_core::commands::EditCommand;
/// use daidalos_core::document::{
///     AreaFill, Color, DocumentName, LayerId, MapDocument, ObjectRef, Paint, ShapeId, TextureRef,
/// };
/// use daidalos_core::export::{
///     AreaChoice, ExportOptions, ExportProgress, Flow, ImageFormat, export_lorkarium,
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
/// export_lorkarium(&map, &options, &NoImages, &mut Silent, &mut file)?;
/// assert!(file.starts_with(br#"{"format":"lorkarium-map""#));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[expect(
    clippy::too_many_arguments,
    reason = "mapa, escolhas, imagens, andamento e destino são portas distintas"
)]
pub fn export_lorkarium(
    map: &MapDocument,
    options: &ExportOptions,
    assets: &impl RenderAssets,
    progress: &mut impl ExportProgress,
    destination: &mut impl Write,
) -> Result<ExportReport, LorkariumError> {
    let contents = Contents::of(map, options)?;
    let view = background_view(map, options, &contents);
    let mut cache = AssetCache::new(assets);
    let picture = background(&view, &mut cache, progress)?;
    let tokens = draw_tokens(&contents, &mut cache)?;
    let file = LkMap::of(map, options.grid, &contents, &picture.data).with(&tokens);
    file.write(destination).map_err(ExportError::from)?;
    progress.report(100);
    Ok(ExportReport {
        missing_objects: picture.missing_objects,
    })
}

/// O fundo é o mapa como o Daidalos o mostra, com as luzes desenhadas; o grid
/// fica de fora porque o Lorkarium desenha o dele.
fn background_view<'a>(
    map: &'a MapDocument,
    options: &'a ExportOptions,
    contents: &Contents,
) -> RenderView<'a> {
    RenderView {
        document: map,
        area: contents.area,
        pixels_per_cell: contents.pixels_per_cell,
        layers: &options.layers,
        unstamped: &options.token_layers,
        grid: false,
        lighting: true,
    }
}

#[cfg(test)]
mod tests;
