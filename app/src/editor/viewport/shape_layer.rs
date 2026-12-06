//! As camadas do documento no viewport: um `g.map-layer` por camada visível,
//! de baixo para cima, só com as formas cuja caixa toca a vista (o mesmo
//! culling do grid). Toda posição de tela sai da [`Camera`].

use std::fmt::Write as _;
use std::rc::Rc;

use daidalos_core::document::{AreaFill, Color, LayerId, MapDocument, ShapeId};
use daidalos_core::geometry::{ShapeView, WorldPoint, WorldRect};
use dioxus::prelude::*;

use super::narrow_to_f32;
use crate::editor::camera::{Camera, CameraError, ViewportSize};

/// Espessura mínima do contorno na tela: abaixo disso ele some.
const MIN_SHAPE_STROKE_PX: f32 = 0.5;

/// Uma camada visível já na tela: o id (a chave do `rsx!`), a opacidade
/// (`0..=1`) e as formas que tocam a vista, na ordem de desenho.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerSvg {
    /// A camada.
    pub id: LayerId,
    /// A opacidade da camada, de 0 a 1.
    pub opacity: f32,
    /// As formas visíveis, de baixo para cima.
    pub shapes: Vec<ShapeSvg>,
}

/// Uma forma já na tela: o contorno geométrico em pixels, o preenchimento
/// (`#rrggbb` ou `none`) e o contorno, se ligado.
#[derive(Debug, Clone, PartialEq)]
pub struct ShapeSvg {
    /// A forma (a chave do `rsx!`).
    pub id: ShapeId,
    /// A geometria em pixels de tela.
    pub outline: ScreenShape,
    /// A cor de preenchimento, `#rrggbb`, ou `none` (a forma é só contorno).
    pub fill: String,
    /// O contorno, se ligado.
    pub stroke: Option<SvgStroke>,
}

/// A geometria de uma forma em pixels de tela, já no formato do elemento SVG.
#[derive(Debug, Clone, PartialEq)]
pub enum ScreenShape {
    /// `<rect>`: canto superior esquerdo e lados.
    Rect {
        /// Canto superior esquerdo, x.
        x: f32,
        /// Canto superior esquerdo, y.
        y: f32,
        /// Largura.
        width: f32,
        /// Altura.
        height: f32,
    },
    /// `<ellipse>`: centro e raios.
    Ellipse {
        /// Centro, x.
        cx: f32,
        /// Centro, y.
        cy: f32,
        /// Raio horizontal.
        rx: f32,
        /// Raio vertical.
        ry: f32,
    },
    /// `<polygon>`: os pontos `"x,y x,y …"`, pintado por even-odd.
    Polygon {
        /// Os pontos no formato do atributo `points`.
        points: String,
    },
}

/// O contorno na tela: cor `#rrggbb` e espessura em pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct SvgStroke {
    /// A cor da linha.
    pub color: String,
    /// A espessura, em pixels (mínimo 0,5).
    pub width: f32,
}

/// As camadas **visíveis** do documento na tela, de baixo para cima, cada uma
/// só com as formas cuja caixa (com o contorno) toca as células visíveis.
///
/// # Errors
///
/// [`CameraError::World`] quando a vista ou uma forma sai do mundo
/// representável.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::camera::{Camera, ViewportSize};
/// use daidalos_app::editor::viewport::layer_shapes;
/// use daidalos_core::document::{DocumentName, MapDocument};
/// use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
///
/// let map = MapDocument::new(DocumentName::new("Cripta")?);
/// let camera = Camera::new(WorldPoint::new(0.0, 0.0)?, PixelsPerCell::DEFAULT);
/// let layers = layer_shapes(camera, ViewportSize::new(956.0, 718.0)?, &map)?;
/// assert_eq!(layers.len(), 1);
/// assert!(layers[0].shapes.is_empty());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn layer_shapes(
    camera: Camera,
    size: ViewportSize,
    document: &MapDocument,
) -> Result<Vec<LayerSvg>, CameraError> {
    let view = visible_world(camera, size)?;
    let mut layers = Vec::new();
    for layer in document.layers().iter().filter(|layer| layer.visible()) {
        let mut shapes = Vec::new();
        for fill in layer.shapes() {
            if touches_view(fill, view)? {
                shapes.push(shape_svg(camera, fill)?);
            }
        }
        let opacity = layer.opacity().get();
        layers.push(LayerSvg {
            id: layer.id(),
            opacity,
            shapes,
        });
    }
    Ok(layers)
}

/// A caixa do mundo coberta pelas células visíveis (a borda da última célula
/// incluída).
fn visible_world(camera: Camera, size: ViewportSize) -> Result<WorldRect, CameraError> {
    let cells = camera.visible_cells(size)?;
    let edge = |index: i32| narrow_to_f32(f64::from(index));
    let (first, last) = (cells.first(), cells.last());
    let min = WorldPoint::new(edge(first.x()), edge(first.y()))?;
    let max = WorldPoint::new(edge(last.x()) + 1.0, edge(last.y()) + 1.0)?;
    Ok(WorldRect::from_corners(min, max))
}

/// A caixa da forma, alargada por meio contorno, cruza a vista.
fn touches_view(fill: &AreaFill, view: WorldRect) -> Result<bool, CameraError> {
    let half = fill.stroke().map_or(0.0, |stroke| stroke.width.get() / 2.0);
    let bounds = fill.bounds();
    let min = bounds.min().offset(-half, -half)?;
    let max = bounds.max().offset(half, half)?;
    Ok(WorldRect::from_corners(min, max).intersects(view))
}

fn shape_svg(camera: Camera, fill: &AreaFill) -> Result<ShapeSvg, CameraError> {
    let stroke = fill.stroke().map(|stroke| SvgStroke {
        color: stroke.color.to_hex(),
        width: (stroke.width.get() * camera.zoom().get()).max(MIN_SHAPE_STROKE_PX),
    });
    Ok(ShapeSvg {
        id: fill.id(),
        outline: screen_shape(camera, fill.geometry().view())?,
        fill: fill.fill().map_or_else(|| "none".to_owned(), Color::to_hex),
        stroke,
    })
}

pub(super) fn screen_shape(
    camera: Camera,
    view: ShapeView<'_>,
) -> Result<ScreenShape, CameraError> {
    match view {
        ShapeView::Rect(rect) => {
            let min = camera.world_to_screen(rect.min())?;
            let max = camera.world_to_screen(rect.max())?;
            Ok(ScreenShape::Rect {
                x: min.x(),
                y: min.y(),
                width: max.x() - min.x(),
                height: max.y() - min.y(),
            })
        }
        ShapeView::Ellipse { center, rx, ry } => {
            let at = camera.world_to_screen(center)?;
            let zoom = camera.zoom().get();
            Ok(ScreenShape::Ellipse {
                cx: at.x(),
                cy: at.y(),
                rx: rx * zoom,
                ry: ry * zoom,
            })
        }
        ShapeView::Polygon(points) => polygon_points(camera, points),
    }
}

pub(super) fn polygon_points(
    camera: Camera,
    points: &[WorldPoint],
) -> Result<ScreenShape, CameraError> {
    let mut text = String::new();
    for point in points {
        let at = camera.world_to_screen(*point)?;
        let separator = if text.is_empty() { "" } else { " " };
        // Escrever numa String não falha.
        let _ = write!(text, "{separator}{:.1},{:.1}", at.x(), at.y());
    }
    Ok(ScreenShape::Polygon { points: text })
}

/// As camadas do documento na tela. Erro da câmera desenha nenhuma camada.
#[component]
pub(super) fn MapLayers(camera: Camera, size: ViewportSize, document: Rc<MapDocument>) -> Element {
    let layers = layer_shapes(camera, size, &document).unwrap_or_else(|error| {
        tracing::warn!(%error, "map layers outside the representable world");
        Vec::new()
    });
    rsx! {
        for layer in layers {
            g {
                key: "{layer.id}",
                class: "map-layer",
                opacity: "{layer.opacity}",
                for shape in layer.shapes {
                    MapShape { key: "{shape.id}", shape }
                }
            }
        }
    }
}

/// Uma forma: `rect`, `ellipse` ou `polygon` (even-odd), com o contorno.
#[component]
fn MapShape(shape: ShapeSvg) -> Element {
    let ShapeSvg {
        outline,
        fill,
        stroke,
        ..
    } = shape;
    let stroke_color = stroke.as_ref().map(|stroke| stroke.color.clone());
    let stroke_width = stroke.map(|stroke| stroke.width.to_string());
    match outline {
        ScreenShape::Rect {
            x,
            y,
            width,
            height,
        } => rsx! {
            rect { x: "{x}", y: "{y}", width: "{width}", height: "{height}", fill, stroke: stroke_color, stroke_width }
        },
        ScreenShape::Ellipse { cx, cy, rx, ry } => rsx! {
            ellipse { cx: "{cx}", cy: "{cy}", rx: "{rx}", ry: "{ry}", fill, stroke: stroke_color, stroke_width }
        },
        ScreenShape::Polygon { points } => rsx! {
            polygon { points, "fill-rule": "evenodd", fill, stroke: stroke_color, stroke_width }
        },
    }
}

#[cfg(test)]
mod tests {
    use daidalos_core::commands::EditCommand;
    use daidalos_core::document::{
        Color, DocumentName, Layer, LayerName, Opacity, ShapeStroke, StrokeWidth,
    };
    use daidalos_core::geometry::{PixelsPerCell, ShapeGeometry};
    use uuid::Uuid;

    use super::*;

    fn point(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).unwrap()
    }

    fn shape_id(n: u128) -> ShapeId {
        ShapeId::from_uuid(Uuid::from_u128(n))
    }

    fn room(id: u128) -> AreaFill {
        let rect = WorldRect::from_corners(point(1.0, 1.0), point(9.0, 7.0));
        let geometry = ShapeGeometry::rect(rect).unwrap();
        AreaFill::new(
            shape_id(id),
            geometry,
            Some(Color::rgb(0x8a, 0x82, 0x73)),
            None,
        )
    }

    fn well(id: u128) -> AreaFill {
        let geometry = ShapeGeometry::ellipse(point(5.0, 4.0), 1.5, 1.5).unwrap();
        let stroke = ShapeStroke {
            color: Color::rgb(0x5b, 0x56, 0x4d),
            width: StrokeWidth::new(0.1).unwrap(),
        };
        AreaFill::new(
            shape_id(id),
            geometry,
            Some(Color::rgb(0x4f, 0x6f, 0x7a)),
            Some(stroke),
        )
    }

    fn far_away(id: u128) -> AreaFill {
        let rect = WorldRect::from_corners(point(100.0, 100.0), point(102.0, 102.0));
        let geometry = ShapeGeometry::rect(rect).unwrap();
        AreaFill::new(shape_id(id), geometry, Some(Color::rgb(0, 0, 0)), None)
    }

    fn crypt_with(shapes: Vec<AreaFill>) -> MapDocument {
        let mut map = MapDocument::new(DocumentName::new("Cripta").unwrap());
        for shape in shapes {
            EditCommand::AddShape {
                layer: LayerId::FIRST,
                shape,
            }
            .apply(&mut map)
            .unwrap();
        }
        map
    }

    fn add_layer(map: &mut MapDocument, id: u128, name: &str) -> LayerId {
        let layer_id = LayerId::from_uuid(Uuid::from_u128(id));
        let layer = Layer::floor(layer_id, LayerName::new(name).unwrap());
        let index = map.layers().len();
        EditCommand::AddLayer { layer, index }.apply(map).unwrap();
        layer_id
    }

    /// 70 px por célula, origem em (−1, −1), a tela da fase.
    fn view() -> (Camera, ViewportSize) {
        let camera = Camera::new(point(-1.0, -1.0), PixelsPerCell::DEFAULT);
        (camera, ViewportSize::new(956.0, 718.0).unwrap())
    }

    fn only_shapes(map: &MapDocument) -> Vec<ShapeSvg> {
        let (camera, size) = view();
        let mut layers = layer_shapes(camera, size, map).unwrap();
        assert_eq!(layers.len(), 1, "{layers:?}");
        layers.remove(0).shapes
    }

    #[test]
    fn rectangle_goes_to_screen_pixels_through_the_camera() {
        let shapes = only_shapes(&crypt_with(vec![room(1)]));
        let expected = ScreenShape::Rect {
            x: 140.0,
            y: 140.0,
            width: 560.0,
            height: 420.0,
        };
        assert_eq!(shapes[0].outline, expected);
        assert_eq!(shapes[0].fill, "#8a8273");
        assert_eq!(shapes[0].stroke, None);
    }

    #[test]
    fn outline_only_shape_is_painted_without_fill() {
        let outline_only = AreaFill::new(shape_id(1), room(1).geometry().clone(), None, None);
        let shapes = only_shapes(&crypt_with(vec![outline_only]));
        assert_eq!(shapes[0].fill, "none");
    }

    #[test]
    fn ellipse_goes_to_screen_with_its_stroke_scaled_by_the_zoom() {
        let shapes = only_shapes(&crypt_with(vec![well(1)]));
        let expected = ScreenShape::Ellipse {
            cx: 420.0,
            cy: 350.0,
            rx: 105.0,
            ry: 105.0,
        };
        assert_eq!(shapes[0].outline, expected);
        let stroke = shapes[0].stroke.clone().unwrap();
        assert_eq!(stroke.color, "#5b564d");
        assert!((stroke.width - 7.0).abs() < 1e-4, "{stroke:?}");
    }

    #[test]
    fn thin_stroke_far_out_keeps_half_a_pixel() {
        let geometry = ShapeGeometry::ellipse(point(5.0, 4.0), 1.5, 1.5).unwrap();
        let hairline = ShapeStroke {
            color: Color::rgb(0, 0, 0),
            width: StrokeWidth::new(0.01).unwrap(),
        };
        let fill = AreaFill::new(
            shape_id(1),
            geometry,
            Some(Color::rgb(1, 1, 1)),
            Some(hairline),
        );
        let camera = Camera::new(point(-1.0, -1.0), PixelsPerCell::new(10.0).unwrap());
        let size = ViewportSize::new(956.0, 718.0).unwrap();
        let map = crypt_with(vec![fill]);
        let shapes = layer_shapes(camera, size, &map).unwrap().remove(0).shapes;
        assert!((shapes[0].stroke.clone().unwrap().width - 0.5).abs() < 1e-6);
    }

    #[test]
    fn polygon_points_are_screen_pairs_in_order() {
        let triangle =
            ShapeGeometry::polygon(vec![point(9.0, 3.0), point(11.0, 3.0), point(11.0, 1.5)])
                .unwrap();
        let corridor = AreaFill::new(shape_id(1), triangle, Some(Color::rgb(1, 2, 3)), None);
        let shapes = only_shapes(&crypt_with(vec![corridor]));
        let expected = ScreenShape::Polygon {
            points: "700.0,280.0 840.0,280.0 840.0,175.0".to_owned(),
        };
        assert_eq!(shapes[0].outline, expected);
    }

    #[test]
    fn shapes_outside_the_view_are_culled() {
        let shapes = only_shapes(&crypt_with(vec![room(1), far_away(2), well(3)]));
        let ids: Vec<ShapeId> = shapes.iter().map(|shape| shape.id).collect();
        assert_eq!(ids, vec![shape_id(1), shape_id(3)]);
    }

    #[test]
    fn stroke_reaching_into_the_view_keeps_the_shape() {
        // A caixa acaba em x = −1,05 (fora da vista em −1); o contorno de 0,2
        // célula entra 0,05.
        let rect = WorldRect::from_corners(point(-3.0, 0.0), point(-1.05, 2.0));
        let stroke = ShapeStroke {
            color: Color::rgb(0, 0, 0),
            width: StrokeWidth::new(0.2).unwrap(),
        };
        let edge = AreaFill::new(
            shape_id(1),
            ShapeGeometry::rect(rect).unwrap(),
            Some(Color::rgb(1, 1, 1)),
            Some(stroke),
        );
        assert_eq!(only_shapes(&crypt_with(vec![edge])).len(), 1);
    }

    #[test]
    fn layers_come_bottom_up_and_hidden_ones_are_left_out() {
        let mut map = crypt_with(vec![room(1)]);
        let hidden = add_layer(&mut map, 10, "Rascunho");
        let top = add_layer(&mut map, 11, "Topo");
        EditCommand::SetLayerVisible {
            id: hidden,
            visible: false,
        }
        .apply(&mut map)
        .unwrap();
        let (camera, size) = view();
        let ids: Vec<LayerId> = layer_shapes(camera, size, &map)
            .unwrap()
            .iter()
            .map(|layer| layer.id)
            .collect();
        assert_eq!(ids, vec![LayerId::FIRST, top]);
    }

    #[test]
    fn layer_carries_its_opacity() {
        let mut map = crypt_with(vec![room(1)]);
        EditCommand::SetLayerOpacity {
            id: LayerId::FIRST,
            opacity: Opacity::new(0.4).unwrap(),
        }
        .apply(&mut map)
        .unwrap();
        let (camera, size) = view();
        let layers = layer_shapes(camera, size, &map).unwrap();
        assert!((layers[0].opacity - 0.4).abs() < 1e-6, "{layers:?}");
    }

    #[test]
    fn document_without_layers_draws_nothing() {
        let mut map = crypt_with(vec![]);
        EditCommand::RemoveLayer { id: LayerId::FIRST }
            .apply(&mut map)
            .unwrap();
        let (camera, size) = view();
        assert_eq!(layer_shapes(camera, size, &map).unwrap(), Vec::new());
    }
}
