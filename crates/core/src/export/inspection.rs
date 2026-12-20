//! A imagem de conferência do mapa: um pedaço ou o conteúdo todo, com as
//! camadas visíveis e, pedidas, as réguas em células.

use super::{AreaChoice, ExportError, ExportOptions, ImageFormat, Preview, PreviewRequest};
use super::{RegionError, export_region, opaque_png, render_preview};
use crate::document::{ExportArea, Layer, LayerContent, LayerId, MapDocument};
use crate::geometry::{CellCoord, PixelsPerCell};
use crate::render::{RenderAssets, ruled};
use crate::texture::decode_rgba;

/// O que se quer ver do mapa.
///
/// # Examples
///
/// Ver [`render_inspection`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InspectionRequest {
    /// O pedaço do mundo; `None` para o do conteúdo.
    pub region: Option<ExportArea>,
    /// Numerar as células numa faixa em cima e à esquerda.
    pub rulers: bool,
    /// Desenhar o grid do mapa.
    pub grid: bool,
    /// Escurecer e iluminar pela cena de luz do mapa.
    pub lighting: bool,
    /// Maior lado do desenho do mapa, em pixels; a faixa das réguas soma a ele.
    pub max_side: u16,
}

/// Desenha o que se vê do mapa: as camadas visíveis e exportáveis (as de Notas
/// nunca), no recorte pedido ou no do conteúdo, como [`render_preview`]. Sem
/// nada desenhado nelas, mostra 20 × 15 células a partir da origem.
///
/// [`Preview::area`] é o pedaço do mundo; `width` e `height` contam a faixa das
/// réguas, quando pedidas.
///
/// # Errors
///
/// [`ExportError`] com o conteúdo grande demais para um recorte (`Region`) ou
/// se a imagem não se desenha ou não se codifica.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{DocumentName, MapDocument, ObjectRef, TextureRef};
/// use daidalos_core::export::{InspectionRequest, render_inspection};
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
/// let map = MapDocument::new(DocumentName::new("Taverna")?);
/// let request = InspectionRequest {
///     region: None,
///     rulers: false,
///     grid: true,
///     lighting: false,
///     max_side: 400,
/// };
/// let seen = render_inspection(&map, &request, &NoImages)?;
/// assert_eq!((seen.area.columns(), seen.area.rows()), (20, 15));
/// assert_eq!((seen.width, seen.height), (400, 300));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn render_inspection(
    map: &MapDocument,
    request: &InspectionRequest,
    assets: &impl RenderAssets,
) -> Result<Preview, ExportError> {
    let layers = inspected_layers(map);
    let area = match request.region {
        Some(region) => region,
        None => content_area(map, &layers)?,
    };
    let mut marked = map.clone();
    marked.set_export_area(Some(area));
    let asked = PreviewRequest {
        layers,
        grid: request.grid,
        lighting: request.lighting,
        area: AreaChoice::Marked,
        max_side: request.max_side,
    };
    let picture = render_preview(&marked, &asked, assets)?;
    if request.rulers {
        return with_rulers(&picture);
    }
    Ok(picture)
}

fn inspected_layers(map: &MapDocument) -> Vec<LayerId> {
    let shown = map
        .layers()
        .iter()
        .filter(|layer| layer.visible() && !matches!(layer.content(), LayerContent::Notes { .. }));
    shown.map(Layer::id).collect()
}

/// A caixa do conteúdo, com a borda da exportação, ou a área do mapa vazio.
fn content_area(map: &MapDocument, layers: &[LayerId]) -> Result<ExportArea, ExportError> {
    let options = ExportOptions {
        format: ImageFormat::Png,
        pixels_per_cell: PixelsPerCell::DEFAULT,
        layers: layers.to_vec(),
        grid: false,
        lighting: false,
        token_layers: Vec::new(),
        area: AreaChoice::Content,
    };
    match export_region(map, &options) {
        Err(RegionError::Empty) => Ok(empty_map_area()),
        found => Ok(found?),
    }
}

/// O que se mostra de um mapa sem desenho: 20 × 15 células a partir da origem.
#[expect(clippy::expect_used, reason = "20 × 15 cabe em 1..=1000")]
fn empty_map_area() -> ExportArea {
    let area = ExportArea::new(CellCoord::new(0, 0), 20, 15);
    area.expect("20 × 15 is within 1..=1000 columns and rows")
}

/// A mesma imagem com a faixa das réguas em cima e à esquerda.
fn with_rulers(picture: &Preview) -> Result<Preview, ExportError> {
    let bitmap = decode_rgba(&picture.png).ok_or_else(|| ExportError::Encode {
        reason: "the drawn map must decode back, got unreadable bytes".to_owned(),
    })?;
    let tile = ruled(&bitmap, picture.area)?;
    Ok(Preview {
        png: opaque_png(tile.width(), tile.height(), tile.rgba())?,
        width: tile.width(),
        height: tile.height(),
        area: picture.area,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{
        AreaFill, Color, DocumentName, LayerId, ObjectRef, Paint, ShapeId, TextureRef,
    };
    use crate::geometry::{ShapeGeometry, WorldPoint, WorldRect};
    use crate::render::RULER_BAND;

    const RED: [u8; 4] = [255, 0, 0, 255];

    struct NoImages;

    impl RenderAssets for NoImages {
        fn texture(&self, _: &TextureRef) -> Option<&[u8]> {
            None
        }

        fn object(&self, _: &ObjectRef) -> Option<&[u8]> {
            None
        }
    }

    fn blank() -> MapDocument {
        MapDocument::new(DocumentName::new("Cripta").unwrap())
    }

    /// Um chão vermelho de `columns` × `rows` células a partir da origem.
    fn red_room(columns: f32, rows: f32) -> MapDocument {
        let mut map = blank();
        let corner = |x, y| WorldPoint::new(x, y).unwrap();
        let rect = WorldRect::from_corners(corner(0.0, 0.0), corner(columns, rows));
        let shape = AreaFill::new(
            ShapeId::from_uuid(uuid::Uuid::from_u128(1)),
            ShapeGeometry::rect(rect).unwrap(),
            Some(Paint::Solid(Color::rgb(255, 0, 0))),
            None,
        );
        let layer = map.layer_mut(LayerId::FIRST).unwrap();
        layer.shapes_mut().push(shape);
        map
    }

    fn area(x: i32, y: i32, columns: u32, rows: u32) -> ExportArea {
        ExportArea::new(CellCoord::new(x, y), columns, rows).unwrap()
    }

    fn request(region: Option<ExportArea>, rulers: bool) -> InspectionRequest {
        InspectionRequest {
            region,
            rulers,
            grid: false,
            lighting: false,
            max_side: 400,
        }
    }

    fn seen(map: &MapDocument, asked: &InspectionRequest) -> Preview {
        render_inspection(map, asked, &NoImages).unwrap()
    }

    fn pixel(preview: &Preview, x: u32, y: u32) -> [u8; 4] {
        let bitmap = decode_rgba(&preview.png).unwrap();
        bitmap.pixels[usize::try_from(y * bitmap.width + x).unwrap()]
    }

    #[test]
    fn map_without_anything_shows_20_by_15_cells_from_the_origin() {
        let preview = seen(&blank(), &request(None, false));
        assert_eq!(preview.area, area(0, 0, 20, 15));
        assert_eq!((preview.width, preview.height), (400, 300));
    }

    #[test]
    fn without_a_region_the_crop_is_the_content_with_the_export_border() {
        let preview = seen(&red_room(10.0, 6.0), &request(None, false));
        assert_eq!(preview.area, area(-1, -1, 12, 8));
    }

    #[test]
    fn asked_region_is_the_area_of_the_answer() {
        let asked = area(-3, 2, 8, 5);
        let preview = seen(&red_room(10.0, 6.0), &request(Some(asked), true));
        assert_eq!(preview.area, asked);
    }

    #[test]
    fn rulers_add_their_band_to_both_sides_of_the_picture() {
        let map = red_room(10.0, 6.0);
        let bare = seen(&map, &request(None, false));
        let ruled = seen(&map, &request(None, true));
        assert_eq!(ruled.width, bare.width + RULER_BAND);
        assert_eq!(ruled.height, bare.height + RULER_BAND);
        let inner = pixel(&ruled, RULER_BAND + 100, RULER_BAND + 100);
        assert_eq!(inner, pixel(&bare, 100, 100));
    }

    #[test]
    fn map_picture_respects_max_side() {
        let mut asked = request(Some(area(0, 0, 100, 50)), false);
        asked.max_side = 300;
        let preview = seen(&blank(), &asked);
        assert_eq!((preview.width, preview.height), (300, 150));
    }

    #[test]
    fn hidden_layer_does_not_show() {
        let mut map = red_room(10.0, 6.0);
        let asked = request(Some(area(0, 0, 10, 6)), false);
        assert_eq!(pixel(&seen(&map, &asked), 200, 100), RED);
        map.layer_mut(LayerId::FIRST).unwrap().set_visible(false);
        assert_ne!(pixel(&seen(&map, &asked), 200, 100), RED);
    }

    #[test]
    fn content_of_hidden_layers_only_shows_the_default_area() {
        let mut map = red_room(30.0, 30.0);
        map.layer_mut(LayerId::FIRST).unwrap().set_visible(false);
        let preview = seen(&map, &request(None, false));
        assert_eq!(preview.area, area(0, 0, 20, 15));
    }

    #[test]
    fn content_too_large_to_crop_is_refused() {
        let asked = request(None, false);
        let refused = render_inspection(&red_room(1500.0, 2.0), &asked, &NoImages);
        assert!(
            matches!(
                refused,
                Err(ExportError::Region(RegionError::TooLarge { .. }))
            ),
            "{refused:?}"
        );
    }

    #[test]
    fn grid_is_drawn_only_when_asked() {
        let mut asked = request(Some(area(0, 0, 4, 4)), false);
        let bare = seen(&blank(), &asked);
        asked.grid = true;
        assert_ne!(seen(&blank(), &asked).png, bare.png);
    }
}
