//! A porta e a janela no viewport: o sprite em fatias (o `opening_layout` do
//! core levado à tela) e os batentes na cor de reserva da parede.

use daidalos_core::document::{Opening, OpeningId, OpeningKind, OpeningSprite};
use daidalos_core::geometry::{OpeningLayout, SpriteSlice};
use dioxus::prelude::*;

use super::super::texture_defs::data_uri;
use super::piece_points;
use crate::editor::camera::{Camera, CameraError};
use crate::services::OpeningPack;

/// A imagem dos sprites, em pixels (`app/assets/openings/`).
const IMAGE_WIDTH: f32 = 280.0;
const IMAGE_HEIGHT: f32 = 160.0;

/// Uma porta ou janela na tela.
#[derive(Debug, Clone, PartialEq)]
pub struct OpeningSvg {
    /// A abertura (a chave do `rsx!`).
    pub id: OpeningId,
    /// Porta ou janela.
    pub kind: OpeningKind,
    /// A imagem que as fatias usam.
    pub sprite: OpeningSprite,
    /// As fatias, da dobradiça para a ponta, folha por folha.
    pub slices: Vec<SliceSvg>,
    /// Os pontos (`"x,y x,y …"`) de cada batente.
    pub jambs: [String; 2],
}

/// Um trecho vertical da imagem já no lugar.
#[derive(Debug, Clone, PartialEq)]
pub struct SliceSvg {
    /// O trecho da imagem, em pixels dela.
    pub view_box: String,
    /// O `matrix()` que leva o quadro unitário do trecho à tela.
    pub transform: String,
}

pub(super) fn opening_svg(
    camera: Camera,
    opening: &Opening,
    layout: &OpeningLayout,
) -> Result<OpeningSvg, CameraError> {
    let slices = layout
        .slices
        .iter()
        .map(|slice| slice_svg(camera, slice))
        .collect::<Result<_, _>>()?;
    let [first, second] = &layout.jambs;
    Ok(OpeningSvg {
        id: opening.id,
        kind: opening.kind,
        sprite: opening.sprite,
        slices,
        jambs: [piece_points(camera, first)?, piece_points(camera, second)?],
    })
}

fn slice_svg(camera: Camera, slice: &SpriteSlice) -> Result<SliceSvg, CameraError> {
    let zoom = camera.zoom().get();
    let origin = camera.world_to_screen(slice.at(0.0, 0.0)?)?;
    let [across_x, across_y, down_x, down_y, ..] = slice.transform;
    // Somar zero tira o sinal do "-0.000" das paredes retas.
    let [ux, uy, vx, vy] = [across_x, across_y, down_x, down_y].map(|term| term * zoom + 0.0);
    let (left_px, top_px) = (origin.x(), origin.y());
    let left = slice.from * IMAGE_WIDTH;
    let width = (slice.to - slice.from) * IMAGE_WIDTH;
    Ok(SliceSvg {
        view_box: format!("{left} 0 {width} {IMAGE_HEIGHT}"),
        transform: format!("matrix({ux:.3} {uy:.3} {vx:.3} {vy:.3} {left_px:.3} {top_px:.3})"),
    })
}

/// O id da definição de um sprite no SVG.
fn sprite_id(sprite: OpeningSprite) -> String {
    format!("opening-sprite-{sprite:?}")
}

/// A imagem de um sprite, uma vez só para todas as fatias que a usam. Como
/// componente, o `data:` só é codificado de novo quando o sprite muda.
#[component]
pub(super) fn SpriteDef(sprite: OpeningSprite) -> Element {
    let href = data_uri(OpeningPack::bytes(sprite));
    rsx! {
        image {
            id: sprite_id(sprite),
            href,
            width: "{IMAGE_WIDTH}",
            height: "{IMAGE_HEIGHT}",
            "preserveAspectRatio": "none",
        }
    }
}

/// As fatias e, por cima das pontas, os batentes. O `transform` fica num `g`:
/// no `svg` aninhado ele é SVG 2 e nem todo webview o aplica.
#[component]
pub(super) fn MapOpening(opening: OpeningSvg, edge: String) -> Element {
    let class = match opening.kind {
        OpeningKind::Door => "wall-door",
        OpeningKind::Window => "wall-window",
    };
    let image = format!("#{}", sprite_id(opening.sprite));
    rsx! {
        g {
            class,
            for (index, slice) in opening.slices.into_iter().enumerate() {
                g {
                    key: "{index}",
                    transform: slice.transform,
                    svg {
                        width: "1",
                        height: "1",
                        "viewBox": slice.view_box,
                        "preserveAspectRatio": "none",
                        r#use { href: image.clone() }
                    }
                }
            }
            for points in opening.jambs {
                polygon { points, fill: "{edge}" }
            }
        }
    }
}
