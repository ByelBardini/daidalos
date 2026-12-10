//! Os itens de chão no SVG: a forma, o traço de pincel (linha de pontas e
//! juntas redondas) e as células (um `path` só, sem costura entre vizinhas).

use std::fmt::Write as _;

use daidalos_core::document::FloorGeometry;
use daidalos_core::geometry::{CellCoord, WorldPoint};
use dioxus::prelude::*;

use super::paint_masks::{ItemMask, ScreenBox};
use super::shape_layer::{ScreenShape, ShapeSvg, SvgStroke, screen_shape};
use crate::editor::camera::{Camera, CameraError};

/// O que um item de chão desenha, em pixels de tela.
#[derive(Debug, Clone, PartialEq)]
pub enum ItemOutline {
    /// Retângulo, elipse ou polígono.
    Shape(ScreenShape),
    /// Traço de pincel: o caminho e a espessura do miolo.
    Stroke {
        /// O atributo `d`.
        path: String,
        /// A espessura da linha.
        width: f32,
    },
    /// Células: um quadrado por subcaminho.
    Cells {
        /// O atributo `d`.
        path: String,
    },
}

/// A geometria do item em pixels de tela.
pub(super) fn item_outline(
    camera: Camera,
    geometry: &FloorGeometry,
) -> Result<ItemOutline, CameraError> {
    Ok(match geometry {
        FloorGeometry::Shape(shape) => ItemOutline::Shape(screen_shape(camera, shape.view())?),
        FloorGeometry::Brush(path) => ItemOutline::Stroke {
            path: brush_path(camera, path.points())?,
            width: path.softness().edge(path.width()).core_width * camera.zoom().get(),
        },
        FloorGeometry::Cells(set) => ItemOutline::Cells {
            path: cells_path(camera, set.cells())?,
        },
    })
}

/// O caminho do traço; um ponto só vira um segmento nulo, que a ponta redonda
/// desenha como bolinha.
pub(super) fn brush_path(camera: Camera, points: &[WorldPoint]) -> Result<String, CameraError> {
    let mut path = String::new();
    for (index, point) in points.iter().enumerate() {
        let at = camera.world_to_screen(*point)?;
        let command = if index == 0 { 'M' } else { 'L' };
        // Escrever numa String não falha.
        let _ = write!(path, "{command}{:.1} {:.1}", at.x(), at.y());
        if points.len() == 1 {
            let _ = write!(path, "L{:.1} {:.1}", at.x(), at.y());
        }
    }
    Ok(path)
}

/// As células num caminho só: com um por célula, a emenda entre vizinhas
/// apareceria.
fn cells_path(camera: Camera, cells: &[CellCoord]) -> Result<String, CameraError> {
    let mut path = String::new();
    for cell in cells {
        let min = camera.world_to_screen(cell.bounds().min())?;
        let max = camera.world_to_screen(cell.bounds().max())?;
        let (x, y) = (min.x(), min.y());
        // Escrever numa String não falha.
        let _ = write!(path, "M{x:.1} {y:.1}H{:.1}V{:.1}H{x:.1}Z", max.x(), max.y());
    }
    Ok(path)
}

/// Um item: a máscara, se há, e o desenho dele.
#[component]
pub(super) fn ItemShape(shape: ShapeSvg) -> Element {
    let ShapeSvg {
        outline,
        fill,
        stroke,
        texture_missing,
        mask,
        ..
    } = shape;
    let missing = texture_missing.then_some("true");
    let Some(mask) = mask else {
        return rsx! { ItemElement { outline, fill, stroke, missing } };
    };
    let url = format!("url(#{})", mask.id);
    // Traço mascarado: a silhueta mora na máscara e a tinta cobre a caixa, sem
    // ser borrada junto.
    let boxed = mask.silhouette.is_some().then_some(mask.region);
    rsx! {
        ItemMask { mask }
        if let Some(ScreenBox { x, y, width, height }) = boxed {
            rect { x: "{x}", y: "{y}", width: "{width}", height: "{height}", fill, "mask": url, "data-texture-missing": missing }
        } else {
            g { "mask": url,
                ItemElement { outline, fill, stroke, missing }
            }
        }
    }
}

/// `rect`, `ellipse` ou `polygon` (even-odd) com o contorno; a linha do traço
/// ou o caminho das células.
#[component]
fn ItemElement(
    outline: ItemOutline,
    fill: String,
    stroke: Option<SvgStroke>,
    missing: Option<&'static str>,
) -> Element {
    let stroke_color = stroke.as_ref().map(|stroke| stroke.color.clone());
    let stroke_width = stroke.map(|stroke| stroke.width.to_string());
    match outline {
        ItemOutline::Shape(ScreenShape::Rect {
            x,
            y,
            width,
            height,
        }) => rsx! {
            rect { x: "{x}", y: "{y}", width: "{width}", height: "{height}", fill, stroke: stroke_color, stroke_width, "data-texture-missing": missing }
        },
        ItemOutline::Shape(ScreenShape::Ellipse { cx, cy, rx, ry }) => rsx! {
            ellipse { cx: "{cx}", cy: "{cy}", rx: "{rx}", ry: "{ry}", fill, stroke: stroke_color, stroke_width, "data-texture-missing": missing }
        },
        ItemOutline::Shape(ScreenShape::Polygon { points }) => rsx! {
            polygon { points, "fill-rule": "evenodd", fill, stroke: stroke_color, stroke_width, "data-texture-missing": missing }
        },
        ItemOutline::Stroke { path, width } => rsx! {
            path { d: path, fill: "none", stroke: fill, stroke_width: "{width}", stroke_linecap: "round", stroke_linejoin: "round", "data-texture-missing": missing }
        },
        ItemOutline::Cells { path } => rsx! {
            path { d: path, fill, "data-texture-missing": missing }
        },
    }
}

#[cfg(test)]
mod tests;
