//! As camadas de Paredes no viewport: cada parede vira os trechos sem os vãos
//! (`wall_pieces` do core) como `polyline`, com o sprite da porta e da janela
//! no vão. Mesmo culling do Chão; toda posição de tela sai da [`Camera`].

mod openings;

use std::fmt::Write as _;

use daidalos_core::document::{LayerId, MapDocument, OpeningSprite, Wall, WallId};
use daidalos_core::geometry::{WorldPoint, WorldRect, opening_layout, wall_pieces};
use dioxus::prelude::*;

use openings::{MapOpening, SpriteDef, opening_svg};
pub use openings::{OpeningSvg, SliceSvg};

use super::texture_defs::TextureDefs;
use crate::editor::camera::{Camera, CameraError, ViewportSize};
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
    /// Os sprites que nenhuma camada de baixo definiu: saem no `<defs>` daqui.
    pub sprites: Vec<OpeningSprite>,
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
    /// A cor lisa da parede, para os batentes da porta e da janela.
    pub edge: String,
    /// A espessura em pixels (mínimo 0,5).
    pub width: f32,
    /// A textura não está disponível e `paint` é a cor de reserva.
    pub texture_missing: bool,
    /// As portas e janelas.
    pub openings: Vec<OpeningSvg>,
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
    let mut defined = Vec::new();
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
            sprites: undefined_sprites(&walls, &mut defined),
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
    let body = WorldRect::from_corners(min, max);
    let drawn = wall
        .openings()
        .iter()
        .filter_map(|opening| opening_layout(wall, opening))
        .fold(body, |acc, layout| acc.union(layout.bounds));
    Ok(drawn.intersects(view))
}

/// Os sprites de `walls` fora de `defined`, que passa a contê-los.
fn undefined_sprites(walls: &[WallSvg], defined: &mut Vec<OpeningSprite>) -> Vec<OpeningSprite> {
    let mut found = Vec::new();
    for opening in walls.iter().flat_map(|wall| &wall.openings) {
        if !defined.contains(&opening.sprite) {
            defined.push(opening.sprite);
            found.push(opening.sprite);
        }
    }
    found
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
    let mut openings = Vec::new();
    for opening in wall.openings() {
        // A `Wall` garante o índice; sem o segmento não há onde desenhar.
        if let Some(layout) = opening_layout(wall, opening) {
            openings.push(opening_svg(camera, opening, &layout)?);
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

/// O `g.map-layer` de uma camada de Paredes.
#[component]
pub(super) fn WallGroup(layer: WallLayerSvg) -> Element {
    rsx! {
        g {
            class: "map-layer",
            opacity: "{layer.opacity}",
            if !layer.sprites.is_empty() {
                defs {
                    for sprite in layer.sprites {
                        SpriteDef { key: "{sprite:?}", sprite }
                    }
                }
            }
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
            MapOpening { key: "{opening.id}", opening, edge: wall.edge.clone() }
        }
    }
}

#[cfg(test)]
mod tests;
