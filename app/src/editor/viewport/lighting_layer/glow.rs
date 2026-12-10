//! A área que é fonte de luz: a forma engrossada até o alcance, esfumada na
//! queda, recortada pelo que ela enxerga (as sombras) e somada em *screen*.

use daidalos_core::geometry::{WorldPoint, WorldRect};
use daidalos_core::lighting::SceneGlow;
use dioxus::prelude::*;

use super::super::shape_layer::{ScreenShape, polygon_points, screen_shape};
use crate::editor::camera::{Camera, CameraError};

/// Uma área acesa já em pixels.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct GlowSvg {
    /// Sufixo dos ids do recorte e do filtro.
    index: usize,
    outline: ScreenShape,
    color: String,
    strength: f32,
    /// Largura do traço: metade passa do contorno.
    stroke: f32,
    /// Desvio do desfoque; zero não filtra.
    deviation: f32,
    /// A região do filtro: `x`, `y`, largura e altura.
    region: [f32; 4],
    reach: Vec<String>,
}

/// As áreas acesas cujo alcance toca a vista.
pub(super) fn seen_glows(
    camera: Camera,
    view: WorldRect,
    glows: &[SceneGlow],
) -> Result<Vec<GlowSvg>, CameraError> {
    let mut seen = Vec::new();
    for glow in glows {
        let reached = widened(glow.geometry.bounds(), glow.radius.get())?;
        if reached.intersects(view) {
            seen.push(glow_svg(camera, glow, reached, seen.len())?);
        }
    }
    Ok(seen)
}

/// Cheia até `radius × (1 − softness)` e zero em `radius`: o traço vai até o
/// meio da queda e o desfoque (±2 desvios) cobre o resto.
fn glow_svg(
    camera: Camera,
    glow: &SceneGlow,
    reached: WorldRect,
    index: usize,
) -> Result<GlowSvg, CameraError> {
    let zoom = camera.zoom().get();
    let (radius, softness) = (glow.radius.get(), glow.softness.get());
    let top_left = camera.world_to_screen(reached.min())?;
    let size = [reached.width() * zoom, reached.height() * zoom];
    Ok(GlowSvg {
        index,
        outline: screen_shape(camera, glow.geometry.view())?,
        color: glow.color.to_hex(),
        strength: glow.strength.get(),
        stroke: 2.0 * radius * (1.0 - softness / 2.0) * zoom,
        deviation: radius * softness / 4.0 * zoom,
        region: [top_left.x(), top_left.y(), size[0], size[1]],
        reach: glow
            .reach
            .iter()
            .map(|polygon| points_of(camera, polygon))
            .collect::<Result<_, _>>()?,
    })
}

fn points_of(camera: Camera, polygon: &[WorldPoint]) -> Result<String, CameraError> {
    // `polygon_points` só devolve polígono; outra forma sairia sem área.
    Ok(match polygon_points(camera, polygon)? {
        ScreenShape::Polygon { points } => points,
        ScreenShape::Rect { .. } | ScreenShape::Ellipse { .. } => String::new(),
    })
}

/// `bounds` com `cells` de folga em cada lado.
fn widened(bounds: WorldRect, cells: f32) -> Result<WorldRect, CameraError> {
    let min = bounds.min().offset(-cells, -cells)?;
    let max = bounds.max().offset(cells, cells)?;
    Ok(WorldRect::from_corners(min, max))
}

/// O recorte (a união dos polígonos), o desfoque e a forma acesa.
#[component]
pub(super) fn GlowShape(glow: GlowSvg) -> Element {
    let GlowSvg {
        index,
        outline,
        color,
        strength,
        stroke,
        deviation,
        region: [x, y, width, height],
        reach,
    } = glow;
    let clip = format!("lighting-reach-{index}");
    let blur = format!("lighting-blur-{index}");
    let filter = (deviation > 0.0).then(|| format!("url(#{blur})"));
    rsx! {
        defs {
            clipPath { id: "{clip}",
                for (piece, points) in reach.into_iter().enumerate() {
                    polygon { key: "{piece}", points }
                }
            }
            if deviation > 0.0 {
                filter {
                    id: "{blur}",
                    "filterUnits": "userSpaceOnUse",
                    x: "{x}",
                    y: "{y}",
                    width: "{width}",
                    height: "{height}",
                    feGaussianBlur { "stdDeviation": "{deviation}" }
                }
            }
        }
        g { clip_path: "url(#{clip})", style: "mix-blend-mode:screen",
            g { filter, opacity: "{strength}",
                Outline { outline, color, stroke }
            }
        }
    }
}

#[component]
fn Outline(outline: ScreenShape, color: String, stroke: f32) -> Element {
    let class = "lighting-glow";
    match outline {
        ScreenShape::Rect {
            x,
            y,
            width,
            height,
        } => rsx! {
            rect { class, x: "{x}", y: "{y}", width: "{width}", height: "{height}", fill: "{color}", stroke: "{color}", "stroke-width": "{stroke}", "stroke-linejoin": "round" }
        },
        ScreenShape::Ellipse { cx, cy, rx, ry } => rsx! {
            ellipse { class, cx: "{cx}", cy: "{cy}", rx: "{rx}", ry: "{ry}", fill: "{color}", stroke: "{color}", "stroke-width": "{stroke}" }
        },
        ScreenShape::Polygon { points } => rsx! {
            polygon { class, points, fill: "{color}", stroke: "{color}", "stroke-width": "{stroke}", "stroke-linejoin": "round" }
        },
    }
}
