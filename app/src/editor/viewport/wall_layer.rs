//! As camadas de Paredes no viewport: cada parede vira os trechos sem os vãos
//! (`wall_pieces` do core) como `polyline`, com a porta e a janela em vetor no
//! vão. Mesmo culling do Chão; toda posição de tela sai da [`Camera`].

use std::fmt::Write as _;

use daidalos_core::document::{
    LayerId, MapDocument, Opening, OpeningId, OpeningKind, Wall, WallId, WallSegment,
};
use daidalos_core::geometry::{WorldPoint, WorldRect, wall_pieces};
use dioxus::prelude::*;

use super::texture_defs::TextureDefs;
use crate::editor::camera::{Camera, CameraError, ScreenPoint, ViewportSize};
use crate::editor::map_editing::LayerKind;

/// Espessura mínima da parede na tela: abaixo disso ela some.
const MIN_WALL_STROKE_PX: f32 = 0.5;

/// Uma camada de Paredes visível já na tela.
#[derive(Debug, Clone, PartialEq)]
pub struct WallLayerSvg {
    /// A camada (a chave do `rsx!`).
    pub id: LayerId,
    /// A opacidade da camada, de 0 a 1.
    pub opacity: f32,
    /// As paredes que tocam a vista, de baixo para cima.
    pub walls: Vec<WallSvg>,
}

/// Uma parede na tela: os trechos sem os vãos e as aberturas.
#[derive(Debug, Clone, PartialEq)]
pub struct WallSvg {
    /// A parede (a chave do `rsx!`).
    pub id: WallId,
    /// Os pontos (`"x,y x,y …"`) de cada trecho.
    pub pieces: Vec<String>,
    /// `#rrggbb` ou `url(#padrão)`.
    pub paint: String,
    /// A cor lisa da parede, para o contorno da porta e da janela.
    pub edge: String,
    /// A espessura em pixels (mínimo 0,5).
    pub width: f32,
    /// A textura não está disponível e `paint` é a cor de reserva.
    pub texture_missing: bool,
    /// As portas e janelas.
    pub openings: Vec<OpeningSvg>,
}

/// Uma porta ou janela na tela: um retângulo no vão, girado como o segmento.
#[derive(Debug, Clone, PartialEq)]
pub struct OpeningSvg {
    /// A abertura (a chave do `rsx!`).
    pub id: OpeningId,
    /// Porta ou janela.
    pub kind: OpeningKind,
    /// O centro do vão, em pixels.
    pub center: ScreenPoint,
    /// O comprimento do vão, em pixels.
    pub length: f32,
    /// O ângulo do segmento, em graus.
    pub angle: f32,
}

/// As camadas de Paredes **visíveis** na tela, de baixo para cima, cada uma só
/// com as paredes cuja caixa (com a espessura) toca as células visíveis.
/// Texturas saem pela cor de reserva.
///
/// # Errors
///
/// [`CameraError::World`] quando a vista ou uma parede sai do mundo
/// representável.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::camera::{Camera, ViewportSize};
/// use daidalos_app::editor::viewport::wall_layer;
/// use daidalos_core::document::{DocumentName, MapDocument};
/// use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
///
/// let map = MapDocument::new(DocumentName::new("Cripta")?);
/// let camera = Camera::new(WorldPoint::new(0.0, 0.0)?, PixelsPerCell::DEFAULT);
/// let layers = wall_layer(camera, ViewportSize::new(956.0, 718.0)?, &map)?;
/// assert!(layers.iter().all(|layer| layer.walls.is_empty()));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn wall_layer(
    camera: Camera,
    size: ViewportSize,
    document: &MapDocument,
) -> Result<Vec<WallLayerSvg>, CameraError> {
    let mut defs = TextureDefs::fallback_only(camera);
    let view = super::shape_layer::visible_world(camera, size)?;
    wall_layers(camera, view, document, &mut defs)
}

/// Como [`wall_layer`], registrando em `defs` os padrões das texturas.
pub(super) fn wall_layers(
    camera: Camera,
    view: WorldRect,
    document: &MapDocument,
    defs: &mut TextureDefs<'_>,
) -> Result<Vec<WallLayerSvg>, CameraError> {
    let mut layers = Vec::new();
    let visible = document
        .layers()
        .iter()
        .filter(|layer| layer.visible() && LayerKind::of(layer) == LayerKind::Walls);
    for layer in visible {
        let mut walls = Vec::new();
        for wall in layer.walls() {
            if touches_view(wall, view)? {
                walls.push(wall_svg(camera, wall, defs)?);
            }
        }
        layers.push(WallLayerSvg {
            id: layer.id(),
            opacity: layer.opacity().get(),
            walls,
        });
    }
    Ok(layers)
}

fn touches_view(wall: &Wall, view: WorldRect) -> Result<bool, CameraError> {
    let half = wall.thickness().get() / 2.0;
    let start = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    let (left, top, right, bottom) = wall.points().iter().fold(start, |acc, point| {
        (
            acc.0.min(point.x()),
            acc.1.min(point.y()),
            acc.2.max(point.x()),
            acc.3.max(point.y()),
        )
    });
    let min = WorldPoint::new(left - half, top - half)?;
    let max = WorldPoint::new(right + half, bottom + half)?;
    Ok(WorldRect::from_corners(min, max).intersects(view))
}

fn wall_svg(
    camera: Camera,
    wall: &Wall,
    defs: &mut TextureDefs<'_>,
) -> Result<WallSvg, CameraError> {
    let painted = defs.paint(wall.paint())?;
    let pieces = wall_pieces(wall)
        .iter()
        .map(|piece| piece_points(camera, piece))
        .collect::<Result<_, _>>()?;
    let segments: Vec<WallSegment> = wall.segments().collect();
    let mut openings = Vec::new();
    for opening in wall.openings() {
        // A `Wall` garante o índice; sem o segmento não há onde desenhar.
        if let Some(segment) = segments.get(opening.segment) {
            openings.push(opening_svg(camera, *segment, opening)?);
        }
    }
    Ok(WallSvg {
        id: wall.id(),
        pieces,
        paint: painted.value,
        edge: wall.paint().fallback_color().to_hex(),
        width: (wall.thickness().get() * camera.zoom().get()).max(MIN_WALL_STROKE_PX),
        texture_missing: painted.missing,
        openings,
    })
}

fn piece_points(camera: Camera, piece: &[WorldPoint]) -> Result<String, CameraError> {
    let mut text = String::new();
    for point in piece {
        let at = camera.world_to_screen(*point)?;
        let separator = if text.is_empty() { "" } else { " " };
        // Escrever numa String não falha.
        let _ = write!(text, "{separator}{:.1},{:.1}", at.x(), at.y());
    }
    Ok(text)
}

fn opening_svg(
    camera: Camera,
    segment: WallSegment,
    opening: &Opening,
) -> Result<OpeningSvg, CameraError> {
    let dx = segment.end.x() - segment.start.x();
    let dy = segment.end.y() - segment.start.y();
    let along = opening.center.get();
    let center = segment.start.offset(dx * along, dy * along)?;
    Ok(OpeningSvg {
        id: opening.id,
        kind: opening.kind,
        center: camera.world_to_screen(center)?,
        length: opening.width.get() * camera.zoom().get(),
        angle: dy.atan2(dx).to_degrees(),
    })
}

/// O `g.map-layer` de uma camada de Paredes.
#[component]
pub(super) fn WallGroup(layer: WallLayerSvg) -> Element {
    rsx! {
        g {
            class: "map-layer",
            opacity: "{layer.opacity}",
            for wall in layer.walls {
                MapWall { key: "{wall.id}", wall }
            }
        }
    }
}

/// Uma parede: os trechos e, por cima, as portas e janelas.
#[component]
fn MapWall(wall: WallSvg) -> Element {
    let missing = wall.texture_missing.then_some("true");
    let width = wall.width;
    rsx! {
        for (index, points) in wall.pieces.into_iter().enumerate() {
            polyline {
                key: "{index}",
                points,
                fill: "none",
                stroke: "{wall.paint}",
                stroke_width: "{width}",
                "stroke-linejoin": "miter",
                "data-texture-missing": missing,
            }
        }
        for opening in wall.openings {
            MapOpening { key: "{opening.id}", opening, height: width, edge: wall.edge.clone() }
        }
    }
}

/// A porta é a folha fechada no vão; a janela, o vidro com a linha central.
#[component]
fn MapOpening(opening: OpeningSvg, height: f32, edge: String) -> Element {
    let (cx, cy) = (opening.center.x(), opening.center.y());
    let (x, y) = (cx - opening.length / 2.0, cy - height / 2.0);
    let end = x + opening.length;
    let turn = format!("rotate({} {cx} {cy})", opening.angle);
    let class = match opening.kind {
        OpeningKind::Door => "wall-door",
        OpeningKind::Window => "wall-window",
    };
    rsx! {
        g {
            class,
            transform: turn,
            stroke: edge,
            rect { x: "{x}", y: "{y}", width: "{opening.length}", height: "{height}" }
            if opening.kind == OpeningKind::Window {
                line { x1: "{x}", y1: "{cy}", x2: "{end}", y2: "{cy}" }
            }
        }
    }
}

#[cfg(test)]
mod tests;
