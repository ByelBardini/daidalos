//! A `<mask>` de um item de chão com borda suave ou recorte de borracha: a
//! silhueta em branco (borrada no traço suave) e os recortes em preto, cada um
//! com o desfoque dele. A tinta por baixo não é borrada.

use daidalos_core::document::{AreaFill, BrushPath, FloorGeometry};
use daidalos_core::geometry::{WorldPoint, WorldRect};
use dioxus::prelude::*;

use super::paint_marks::brush_path;
use crate::editor::camera::{Camera, CameraError};

/// Até onde o desfoque gaussiano aparece, em desvios.
const BLUR_REACH: f32 = 3.0;

/// Uma caixa em pixels de tela.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenBox {
    /// Canto superior esquerdo, x.
    pub x: f32,
    /// Canto superior esquerdo, y.
    pub y: f32,
    /// Largura.
    pub width: f32,
    /// Altura.
    pub height: f32,
}

/// Um traço da máscara em pixels: o caminho, a espessura do miolo e o desvio
/// do desfoque (0 = borda dura).
#[derive(Debug, Clone, PartialEq)]
pub struct MaskStroke {
    /// O atributo `d`.
    pub path: String,
    /// A espessura da linha.
    pub width: f32,
    /// O `stdDeviation` do desfoque.
    pub deviation: f32,
}

/// A máscara de um item, na região que aparece.
#[derive(Debug, Clone, PartialEq)]
pub struct MaskSvg {
    /// O id do `<mask>`.
    pub id: String,
    /// A região da máscara (a caixa do item, recortada na vista).
    pub region: ScreenBox,
    /// A silhueta do traço; sem ela, a região inteira fica à mostra.
    pub silhouette: Option<MaskStroke>,
    /// Os recortes da borracha.
    pub cuts: Vec<MaskStroke>,
}

/// A máscara de `item`, quando ele precisa de uma.
pub(super) fn item_mask(
    camera: Camera,
    view: WorldRect,
    item: &AreaFill,
) -> Result<Option<MaskSvg>, CameraError> {
    let silhouette = match item.geometry() {
        FloorGeometry::Brush(path) if blurred(item) || !item.erasures().is_empty() => path,
        FloorGeometry::Shape(_) | FloorGeometry::Cells(_) if !item.erasures().is_empty() => {
            return mask_of(camera, view, item, None).map(Some);
        }
        _ => return Ok(None),
    };
    let silhouette = mask_stroke(camera, silhouette)?;
    mask_of(camera, view, item, Some(silhouette)).map(Some)
}

fn mask_of(
    camera: Camera,
    view: WorldRect,
    item: &AreaFill,
    silhouette: Option<MaskStroke>,
) -> Result<MaskSvg, CameraError> {
    let cuts = item.erasures().iter();
    Ok(MaskSvg {
        id: format!("mask-{}", item.id()),
        region: screen_box(camera, overlap(item_box(item)?, view)?)?,
        silhouette,
        cuts: cuts
            .map(|cut| mask_stroke(camera, cut))
            .collect::<Result<_, _>>()?,
    })
}

fn blurred(item: &AreaFill) -> bool {
    soft_reach(item) > 0.0
}

/// Quanto o desfoque do traço passa da borda dele, em células.
fn soft_reach(item: &AreaFill) -> f32 {
    match item.geometry() {
        FloorGeometry::Brush(path) => BLUR_REACH * path.softness().edge(path.width()).deviation,
        FloorGeometry::Shape(_) | FloorGeometry::Cells(_) => 0.0,
    }
}

fn mask_stroke(camera: Camera, path: &BrushPath) -> Result<MaskStroke, CameraError> {
    let edge = path.softness().edge(path.width());
    Ok(MaskStroke {
        path: brush_path(camera, path.points())?,
        width: edge.core_width * camera.zoom().get(),
        deviation: edge.deviation * camera.zoom().get(),
    })
}

/// A parte de `a` dentro de `b`: um traço comprido não pede máscara nem filtro
/// maiores que a vista.
fn overlap(a: WorldRect, b: WorldRect) -> Result<WorldRect, CameraError> {
    let min = WorldPoint::new(a.min().x().max(b.min().x()), a.min().y().max(b.min().y()))?;
    let max = WorldPoint::new(a.max().x().min(b.max().x()), a.max().y().min(b.max().y()))?;
    Ok(WorldRect::from_corners(min, max))
}

fn screen_box(camera: Camera, rect: WorldRect) -> Result<ScreenBox, CameraError> {
    let min = camera.world_to_screen(rect.min())?;
    let max = camera.world_to_screen(rect.max())?;
    Ok(ScreenBox {
        x: min.x(),
        y: min.y(),
        width: max.x() - min.x(),
        height: max.y() - min.y(),
    })
}

/// A caixa do mundo que o item ocupa no desenho: com meio contorno e o que o
/// desfoque passa da borda.
pub(super) fn item_box(item: &AreaFill) -> Result<WorldRect, CameraError> {
    let half = item.stroke().map_or(0.0, |stroke| stroke.width.get() / 2.0);
    let margin = half.max(soft_reach(item));
    let bounds = item.bounds();
    let min = bounds.min().offset(-margin, -margin)?;
    let max = bounds.max().offset(margin, margin)?;
    Ok(WorldRect::from_corners(min, max))
}

/// O `<defs>` com a máscara e os filtros dela.
#[component]
pub(super) fn ItemMask(mask: MaskSvg) -> Element {
    let MaskSvg {
        id,
        region,
        silhouette,
        cuts,
    } = mask;
    let ScreenBox {
        x,
        y,
        width,
        height,
    } = region;
    rsx! {
        defs {
            mask {
                id: "{id}",
                "maskUnits": "userSpaceOnUse",
                x: "{x}",
                y: "{y}",
                width: "{width}",
                height: "{height}",
                if let Some(stroke) = silhouette {
                    MaskPath { stroke, color: "#fff", filter: format!("{id}-s"), region }
                } else {
                    rect { x: "{x}", y: "{y}", width: "{width}", height: "{height}", fill: "#fff" }
                }
                for (index, stroke) in cuts.into_iter().enumerate() {
                    MaskPath { key: "{index}", stroke, color: "#000", filter: format!("{id}-c{index}"), region }
                }
            }
        }
    }
}

/// Um traço da máscara e, se ele é suave, o filtro dele.
#[component]
fn MaskPath(stroke: MaskStroke, color: &'static str, filter: String, region: ScreenBox) -> Element {
    let MaskStroke {
        path,
        width,
        deviation,
    } = stroke;
    let soft = deviation > 0.0;
    let url = soft.then(|| format!("url(#{filter})"));
    // A região sobra o alcance do desfoque: o que está fora dela não entra na
    // conta, e a borda da caixa sairia mais fraca.
    let spread = BLUR_REACH * deviation;
    rsx! {
        if soft {
            filter {
                id: "{filter}",
                "filterUnits": "userSpaceOnUse",
                x: "{region.x - spread}",
                y: "{region.y - spread}",
                width: "{region.width + 2.0 * spread}",
                height: "{region.height + 2.0 * spread}",
                feGaussianBlur { "stdDeviation": "{deviation}" }
            }
        }
        path {
            d: path,
            fill: "none",
            stroke: color,
            stroke_width: "{width}",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "filter": url,
        }
    }
}
