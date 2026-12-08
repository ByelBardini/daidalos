//! As camadas do documento no viewport: um `g.map-layer` por camada visível,
//! de baixo para cima, só com as formas cuja caixa toca a vista (o mesmo
//! culling do grid). Aqui se desenham as de Chão; as de Paredes e as de
//! Objetos têm o desenho delas, e as três saem na ordem do documento. Toda
//! posição de tela sai da [`Camera`].

use std::fmt::Write as _;
use std::rc::Rc;
use std::sync::Arc;

use daidalos_core::document::{AreaFill, LayerId, MapDocument, ShapeId};
use daidalos_core::geometry::{ShapeView, WorldPoint, WorldRect};
use dioxus::prelude::*;

use super::narrow_to_f32;
use super::object_layer::{
    ObjectDataCache, ObjectDefs, ObjectGroup, ObjectImage, ObjectImageDef, ObjectLayerSvg,
    object_layers,
};
use super::texture_defs::{PatternSvg, TextureDataCache, TextureDefs};
use super::wall_layer::{WallGroup, WallLayerSvg, wall_layers};
use crate::editor::ObjectImports;
use crate::editor::camera::{Camera, CameraError, ViewportSize};
use crate::editor::map_editing::LayerKind;
use crate::services::{ObjectStore, TextureStore};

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
    /// A cor de preenchimento, `#rrggbb`, `url(#padrão)` ou `none` (a forma é
    /// só contorno).
    pub fill: String,
    /// O contorno, se ligado.
    pub stroke: Option<SvgStroke>,
    /// O preenchimento ou o contorno é textura que não está disponível e saiu
    /// pela cor de reserva.
    pub texture_missing: bool,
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

/// O contorno na tela: cor `#rrggbb` (ou `url(#padrão)`) e espessura em
/// pixels.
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
    let mut defs = TextureDefs::fallback_only(camera);
    map_layers(camera, size, document, &mut defs)
}

/// Uma camada já na tela, de um tipo ou de outro.
#[derive(Debug, Clone, PartialEq)]
enum DrawnLayer {
    Floor(LayerSvg),
    Walls(WallLayerSvg),
    Objects(ObjectLayerSvg),
}

/// Quem junta as definições durante o desenho.
struct MapDefs<'a> {
    textures: TextureDefs<'a>,
    objects: ObjectDefs<'a>,
}

/// O desenho do documento: as camadas e o que o `<defs>` precisa para elas.
struct DrawnMap {
    layers: Vec<DrawnLayer>,
    patterns: Vec<PatternSvg>,
    images: Vec<ObjectImage>,
}

/// As camadas na ordem do documento, os padrões usados (sem repetir, de Chão e
/// de Paredes) e as imagens dos objetos.
///
/// # Errors
///
/// [`CameraError::World`] como em [`layer_shapes`].
fn drawn_map(
    camera: Camera,
    size: ViewportSize,
    document: &MapDocument,
    mut defs: MapDefs<'_>,
) -> Result<DrawnMap, CameraError> {
    let floors = map_layers(camera, size, document, &mut defs.textures)?;
    let view = visible_world(camera, size)?;
    let walls = wall_layers(camera, view, document, &mut defs.textures)?;
    let objects = object_layers(camera, view, document, &mut defs.objects)?;
    let mut layers: Vec<DrawnLayer> = floors.into_iter().map(DrawnLayer::Floor).collect();
    let drawn = walls.into_iter().filter(|layer| !layer.walls.is_empty());
    layers.extend(drawn.map(DrawnLayer::Walls));
    layers.extend(objects.into_iter().map(DrawnLayer::Objects));
    layers.sort_by_key(|layer| position_in(document, layer));
    Ok(DrawnMap {
        layers,
        patterns: defs.textures.into_patterns(),
        images: defs.objects.into_images(),
    })
}

fn position_in(document: &MapDocument, drawn: &DrawnLayer) -> Option<usize> {
    let id = match drawn {
        DrawnLayer::Floor(layer) => layer.id,
        DrawnLayer::Walls(layer) => layer.id,
        DrawnLayer::Objects(layer) => layer.id,
    };
    document.layers().iter().position(|layer| layer.id() == id)
}

fn map_layers(
    camera: Camera,
    size: ViewportSize,
    document: &MapDocument,
    defs: &mut TextureDefs<'_>,
) -> Result<Vec<LayerSvg>, CameraError> {
    let view = visible_world(camera, size)?;
    let mut layers = Vec::new();
    let floors = document
        .layers()
        .iter()
        .filter(|layer| layer.visible() && LayerKind::of(layer) == LayerKind::Floor);
    for layer in floors {
        let mut shapes = Vec::new();
        for fill in layer.shapes() {
            if touches_view(fill, view)? {
                shapes.push(shape_svg(camera, fill, defs)?);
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
pub(super) fn visible_world(camera: Camera, size: ViewportSize) -> Result<WorldRect, CameraError> {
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

fn shape_svg(
    camera: Camera,
    fill: &AreaFill,
    defs: &mut TextureDefs<'_>,
) -> Result<ShapeSvg, CameraError> {
    let mut texture_missing = false;
    let stroke = match fill.stroke() {
        Some(stroke) => {
            let painted = defs.paint(&stroke.paint)?;
            texture_missing |= painted.missing;
            Some(SvgStroke {
                color: painted.value,
                width: (stroke.width.get() * camera.zoom().get()).max(MIN_SHAPE_STROKE_PX),
            })
        }
        None => None,
    };
    let fill_color = match fill.fill() {
        Some(paint) => {
            let painted = defs.paint(paint)?;
            texture_missing |= painted.missing;
            painted.value
        }
        None => "none".to_owned(),
    };
    Ok(ShapeSvg {
        id: fill.id(),
        outline: screen_shape(camera, fill.geometry().view())?,
        fill: fill_color,
        stroke,
        texture_missing,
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

/// As camadas do documento na tela, com as texturas e os objetos importados
/// lidos do `TextureStore` e do `ObjectStore` do contexto (sem eles só os
/// pacotes iniciais aparecem). Erro da câmera desenha nenhuma camada.
#[component]
pub(super) fn MapLayers(camera: Camera, size: ViewportSize, document: Rc<MapDocument>) -> Element {
    let texture_cache = use_hook(TextureDataCache::default);
    let object_cache = use_hook(ObjectDataCache::default);
    let textures = try_consume_context::<Arc<dyn TextureStore>>();
    let objects = try_consume_context::<Arc<dyn ObjectStore>>();
    // Ler assina: um objeto importado redesenha o mapa sem o documento mudar.
    if let Some(ObjectImports(imports)) = try_consume_context() {
        imports.read();
    }
    let defs = MapDefs {
        textures: TextureDefs::new(camera, textures.as_deref(), &texture_cache),
        objects: ObjectDefs::new(objects.as_deref(), &object_cache),
    };
    let drawn = drawn_map(camera, size, &document, defs);
    let DrawnMap {
        layers,
        patterns,
        images,
    } = drawn.unwrap_or_else(|error| {
        tracing::warn!(%error, "map layers outside the representable world");
        DrawnMap {
            layers: Vec::new(),
            patterns: Vec::new(),
            images: Vec::new(),
        }
    });
    rsx! {
        if !patterns.is_empty() || !images.is_empty() {
            defs {
                for pattern in patterns {
                    TexturePattern { key: "{pattern.id}", pattern }
                }
                for image in images {
                    ObjectImageDef { key: "{image.id}", image }
                }
            }
        }
        for layer in layers {
            match layer {
                DrawnLayer::Floor(layer) => rsx! {
                    g {
                        key: "{layer.id}",
                        class: "map-layer",
                        opacity: "{layer.opacity}",
                        for shape in layer.shapes {
                            MapShape { key: "{shape.id}", shape }
                        }
                    }
                },
                DrawnLayer::Walls(layer) => rsx! {
                    WallGroup { key: "{layer.id}", layer }
                },
                DrawnLayer::Objects(layer) => rsx! {
                    ObjectGroup { key: "{layer.id}", layer }
                },
            }
        }
    }
}

/// Um ladrilho de textura em pixels de tela, ancorado na origem do mundo.
#[component]
fn TexturePattern(pattern: PatternSvg) -> Element {
    let PatternSvg {
        id,
        x,
        y,
        size,
        href,
    } = pattern;
    let href = href.to_string();
    rsx! {
        pattern {
            id,
            "patternUnits": "userSpaceOnUse",
            x: "{x}",
            y: "{y}",
            width: "{size}",
            height: "{size}",
            image { href, width: "{size}", height: "{size}", "preserveAspectRatio": "none" }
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
        texture_missing,
        ..
    } = shape;
    let stroke_color = stroke.as_ref().map(|stroke| stroke.color.clone());
    let stroke_width = stroke.map(|stroke| stroke.width.to_string());
    let missing = texture_missing.then_some("true");
    match outline {
        ScreenShape::Rect {
            x,
            y,
            width,
            height,
        } => rsx! {
            rect { x: "{x}", y: "{y}", width: "{width}", height: "{height}", fill, stroke: stroke_color, stroke_width, "data-texture-missing": missing }
        },
        ScreenShape::Ellipse { cx, cy, rx, ry } => rsx! {
            ellipse { cx: "{cx}", cy: "{cy}", rx: "{rx}", ry: "{ry}", fill, stroke: stroke_color, stroke_width, "data-texture-missing": missing }
        },
        ScreenShape::Polygon { points } => rsx! {
            polygon { points, "fill-rule": "evenodd", fill, stroke: stroke_color, stroke_width, "data-texture-missing": missing }
        },
    }
}

#[cfg(test)]
mod tests;
