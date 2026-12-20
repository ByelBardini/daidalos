//! O desenho do mapa em pixels, ladrilho a ladrilho: o fundo, as camadas de
//! Chão, de Paredes e de Objetos, a iluminação e o grid, como o viewport do
//! editor os mostra (sem o teto de escuro).
//! O único lugar do projeto que usa o `tiny-skia`.

use thiserror::Error;
use tiny_skia::{Color as SkiaColor, FillRule, Path, Pixmap, PixmapPaint, Transform};

use crate::document::{ExportArea, Layer, LayerContent, LayerId, MapDocument};
use crate::geometry::PixelsPerCell;

mod assets;
mod blur;
mod canvas;
mod contact_sheet;
mod floor;
mod glow;
mod grid;
mod layer_filter;
mod lighting;
mod marks;
mod mask;
mod objects;
mod openings;
mod paint;
mod path;
mod rulers;
mod sprite;
mod text;
mod walls;

pub use assets::{AssetCache, RenderAssets};
pub use contact_sheet::{ContactItem, ContactSheetError, render_contact_sheet};
pub(crate) use marks::{Mark, Pin, TextMark, blank_tile, paste, stamp};
#[cfg(test)]
pub(crate) use rulers::RULER_BAND;
pub(crate) use rulers::ruled;
pub(crate) use sprite::object_sprite;
pub(crate) use text::Typeface;

use canvas::{PixelRect, Projection, over, whole};
use mask::Coverage;
use paint::Ink;

/// O que se desenha: o documento, o pedaço do mundo, a escala e as camadas. A
/// visibilidade gravada no documento não conta, só a lista.
///
/// # Examples
///
/// Ver [`render_tile`].
#[derive(Debug, Clone, Copy)]
pub struct RenderView<'a> {
    /// O mapa.
    pub document: &'a MapDocument,
    /// O pedaço do mundo que vira a imagem.
    pub area: ExportArea,
    /// A escala da imagem.
    pub pixels_per_cell: PixelsPerCell,
    /// As camadas que saem.
    pub layers: &'a [LayerId],
    /// Camadas de Objetos cujos desenhos ficam de fora; a luz e a sombra
    /// deles continuam valendo.
    pub unstamped: &'a [LayerId],
    /// Desenhar o grid do mapa, por cima de tudo.
    pub grid: bool,
    /// Escurecer e iluminar pela cena de luz do mapa, se ele a tem ligada.
    pub lighting: bool,
}

/// Um pedaço da imagem final, em pixels a partir do canto superior esquerdo.
///
/// # Examples
///
/// ```
/// use daidalos_core::render::TileRect;
///
/// let tile = TileRect { x: 0, y: 512, width: 512, height: 512 };
/// assert_eq!(tile.y, 512);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileRect {
    /// Coluna do primeiro pixel.
    pub x: u32,
    /// Linha do primeiro pixel.
    pub y: u32,
    /// Largura.
    pub width: u32,
    /// Altura.
    pub height: u32,
}

/// Um ladrilho desenhado.
///
/// # Examples
///
/// Ver [`render_tile`].
#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    pixmap: Pixmap,
}

impl Tile {
    /// Largura em pixels.
    ///
    /// # Examples
    ///
    /// Ver [`render_tile`].
    #[must_use]
    pub fn width(&self) -> u32 {
        self.pixmap.width()
    }

    /// Altura em pixels.
    ///
    /// # Examples
    ///
    /// Ver [`render_tile`].
    #[must_use]
    pub fn height(&self) -> u32 {
        self.pixmap.height()
    }

    /// Os pixels, linha a linha, em RGBA. O fundo é opaco, então o alfa é
    /// sempre 255.
    ///
    /// # Examples
    ///
    /// Ver [`render_tile`].
    #[must_use]
    pub fn rgba(&self) -> &[u8] {
        self.pixmap.data()
    }
}

/// O que ficou de fora da imagem.
///
/// # Examples
///
/// Ver [`render_report`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RenderReport {
    /// Objetos da imagem sem arquivo que se leia.
    pub missing_objects: u32,
}

/// O que a imagem de `view` deixa de fora: os objetos das camadas escolhidas
/// que tocam a área e não têm arquivo que se leia. Uma conta para a imagem
/// inteira, não por ladrilho.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{
///     DocumentName, ExportArea, LayerId, MapDocument, ObjectRef, TextureRef,
/// };
/// use daidalos_core::geometry::{CellCoord, PixelsPerCell};
/// use daidalos_core::render::{AssetCache, RenderAssets, RenderView, render_report};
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
/// let map = MapDocument::new(DocumentName::new("Taverna")?);
/// let view = RenderView {
///     document: &map,
///     area: ExportArea::new(CellCoord::new(0, 0), 2, 1)?,
///     pixels_per_cell: PixelsPerCell::DEFAULT,
///     layers: &[LayerId::THIRD],
///     unstamped: &[],
///     grid: false,
///     lighting: false,
/// };
/// let report = render_report(&view, &mut AssetCache::new(&NoImages));
/// assert_eq!(report.missing_objects, 0);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn render_report(view: &RenderView<'_>, assets: &mut AssetCache<'_>) -> RenderReport {
    let area = view.area.bounds();
    let missing = chosen_layers(view)
        .flat_map(Layer::objects)
        .filter(|object| object.bounds().intersects(area))
        .filter(|object| assets.image(&object.asset).is_none())
        .count();
    RenderReport {
        missing_objects: u32::try_from(missing).unwrap_or(u32::MAX),
    }
}

/// Ladrilho que não se desenha.
///
/// # Examples
///
/// ```
/// use daidalos_core::render::{RenderError, TileRect};
///
/// let rect = TileRect { x: 0, y: 0, width: 0, height: 8 };
/// let error = RenderError::TileSize { rect };
/// assert!(error.to_string().contains("0 × 8"));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum RenderError {
    /// Sem pixels, ou grande demais para um buffer.
    #[error(
        "tile must have at least 1 × 1 px and fit in memory, got {} × {} at ({}, {})",
        .rect.width, .rect.height, .rect.x, .rect.y
    )]
    TileSize {
        /// O ladrilho pedido.
        rect: TileRect,
    },
}

/// Desenha o pedaço `rect` da imagem de `view`: o fundo do mapa, de baixo para
/// cima as camadas escolhidas e, pedidos, a luz e o grid. O mesmo pixel sai
/// igual em qualquer ladrilho.
///
/// # Errors
///
/// [`RenderError::TileSize`] para ladrilho vazio ou que não cabe na memória.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{
///     DocumentName, ExportArea, LayerId, MapDocument, ObjectRef, TextureRef,
/// };
/// use daidalos_core::geometry::{CellCoord, PixelsPerCell};
/// use daidalos_core::render::{AssetCache, RenderAssets, RenderView, TileRect, render_tile};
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
/// let map = MapDocument::new(DocumentName::new("Taverna")?);
/// let view = RenderView {
///     document: &map,
///     area: ExportArea::new(CellCoord::new(0, 0), 2, 1)?,
///     pixels_per_cell: PixelsPerCell::DEFAULT,
///     layers: &[LayerId::FIRST],
///     unstamped: &[],
///     grid: true,
///     lighting: true,
/// };
/// let rect = TileRect { x: 0, y: 0, width: 140, height: 70 };
/// let tile = render_tile(&view, &mut AssetCache::new(&NoImages), rect)?;
/// assert_eq!((tile.width(), tile.height()), (140, 70));
/// assert_eq!(tile.rgba().len(), 140 * 70 * 4);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn render_tile(
    view: &RenderView<'_>,
    assets: &mut AssetCache<'_>,
    rect: TileRect,
) -> Result<Tile, RenderError> {
    let refused = RenderError::TileSize { rect };
    let region = pixel_rect(rect).ok_or(refused)?;
    let mut pixmap = Pixmap::new(rect.width, rect.height).ok_or(refused)?;
    pixmap.fill(background(view.document));
    let projection = projection_of(view);
    for layer in stamped_layers(view) {
        let mut group = Pixmap::new(rect.width, rect.height).ok_or(refused)?;
        Surface::new(projection, region, &mut group).draw_content(layer, assets);
        compose(&mut pixmap, &group, layer.opacity().get());
    }
    if view.lighting {
        let mut surface = Surface::new(projection, region, &mut pixmap);
        lighting::shade(view, &mut assets.scene, &mut surface);
    }
    if view.grid {
        let mut surface = Surface::new(projection, region, &mut pixmap);
        grid::draw(&mut surface, view.area, view.document.grid());
    }
    Ok(Tile { pixmap })
}

/// As camadas pedidas, na ordem do documento.
fn chosen_layers<'a>(view: &RenderView<'a>) -> impl Iterator<Item = &'a Layer> {
    let layers = view.layers;
    let all = view.document.layers().iter();
    all.filter(move |layer| layers.contains(&layer.id()))
}

/// As camadas que têm o que desenhar: as de `unstamped` com objetos ficam de fora.
fn stamped_layers<'a>(view: &RenderView<'a>) -> impl Iterator<Item = &'a Layer> {
    let unstamped = view.unstamped;
    chosen_layers(view)
        .filter(move |layer| !unstamped.contains(&layer.id()) || layer.objects().is_empty())
}

/// Um buffer do tamanho do ladrilho e onde ele cai na imagem.
struct Surface<'a> {
    projection: Projection,
    region: PixelRect,
    pixmap: &'a mut Pixmap,
}

impl<'a> Surface<'a> {
    fn new(projection: Projection, region: PixelRect, pixmap: &'a mut Pixmap) -> Self {
        Self {
            projection,
            region,
            pixmap,
        }
    }

    fn draw_content(&mut self, layer: &Layer, assets: &mut AssetCache<'_>) {
        match layer.content() {
            LayerContent::Floor { shapes } => {
                let painter = floor::FloorPainter {
                    projection: self.projection,
                    region: self.region,
                    assets,
                    group: self.pixmap,
                };
                painter.draw_all(shapes);
            }
            LayerContent::Walls { walls } => walls::draw(self, walls, assets),
            LayerContent::Objects { objects } => objects::draw(self, objects, assets),
            LayerContent::Lighting { .. } | LayerContent::Notes { .. } => {}
        }
    }

    /// Preenche `path` (em pixels da imagem) com a tinta.
    fn fill(&mut self, path: &Path, ink: &Ink) {
        self.paint(path, |x, y| ink.at(x, y));
    }

    /// Preenche `path` com a cor que `color` dá a cada pixel, pré-multiplicada.
    fn paint(&mut self, path: &Path, color: impl Fn(i32, i32) -> [u8; 4]) {
        let Some(rect) = pixels_of(path).intersect(self.region) else {
            return;
        };
        let coverage = Coverage::of(path, FillRule::Winding, rect);
        let region = self.region;
        let pixels = self.pixmap.data_mut().as_chunks_mut::<4>().0;
        for (x, y) in rect.pixels() {
            let alpha = coverage.at(x, y);
            if alpha > 0 {
                let at = region.index_of(x, y);
                pixels[at] = over(pixels[at], color(x, y), alpha);
            }
        }
    }
}

fn projection_of(view: &RenderView<'_>) -> Projection {
    Projection {
        corner: view.area.bounds().min(),
        pixels_per_cell: view.pixels_per_cell,
    }
}

fn pixel_rect(rect: TileRect) -> Option<PixelRect> {
    let x0 = i32::try_from(rect.x).ok()?;
    let y0 = i32::try_from(rect.y).ok()?;
    let x1 = x0.checked_add(i32::try_from(rect.width).ok()?)?;
    let y1 = y0.checked_add(i32::try_from(rect.height).ok()?)?;
    Some(PixelRect { x0, y0, x1, y1 })
}

fn background(document: &MapDocument) -> SkiaColor {
    let color = document.background();
    SkiaColor::from_rgba8(color.red(), color.green(), color.blue(), u8::MAX)
}

/// A camada entra inteira com a opacidade dela: itens sobrepostos não se somam.
fn compose(canvas: &mut Pixmap, group: &Pixmap, opacity: f32) {
    let paint = PixmapPaint {
        opacity,
        ..PixmapPaint::default()
    };
    canvas.draw_pixmap(0, 0, group.as_ref(), &paint, Transform::identity(), None);
}

/// Os pixels que a caixa do caminho toca.
fn pixels_of(path: &Path) -> PixelRect {
    let bounds = path.bounds();
    PixelRect {
        x0: whole(bounds.left().floor()),
        y0: whole(bounds.top().floor()),
        x1: whole(bounds.right().ceil()),
        y1: whole(bounds.bottom().ceil()),
    }
}

#[cfg(test)]
mod tests;
