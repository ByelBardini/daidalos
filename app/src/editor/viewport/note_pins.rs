//! O pino de cada nota do mestre, por cima do grid e fora do `g.lighting` (a
//! luz não o escurece): quadrado de tamanho fixo na tela, com o ícone e, num
//! selo no canto, o número.

use std::fmt::Write as _;
use std::rc::Rc;

use daidalos_core::document::{
    Layer, MapDocument, NumberedNote, Opacity, OutlineStep, numbered_notes,
};
use dioxus::prelude::*;

use super::paint_masks::ScreenBox;
use super::shape_layer::visible_world;
use crate::editor::camera::{Camera, CameraError, ScreenPoint, ViewportSize};
use crate::editor::note_gesture::{PIN_HALF_PX, PIN_SIZE_PX};

/// Metade do contorno de 1,5 px, que sai para fora do quadrado.
const PIN_STROKE_OVERHANG_PX: f32 = 0.75;

/// O selo do número, relativo ao canto de cima à esquerda do pino.
const BADGE_CENTER_X_PX: f32 = 29.5;
const BADGE_TOP_PX: f32 = -9.0;
const BADGE_HEIGHT_PX: f32 = 17.0;
const BADGE_MIN_WIDTH_PX: f32 = 19.0;
const BADGE_DIGIT_WIDTH_PX: f32 = 7.0;
const BADGE_PADDING_PX: f32 = 5.0;

/// O que o SVG escreve de um pino; `left` e `top` são o canto na tela.
struct PinSvg {
    left: f32,
    top: f32,
    opacity: f32,
    fill: String,
    icon: String,
    number: usize,
    badge_width: f32,
}

/// Um pino por nota das camadas de Notas visíveis que caia na tela; sem pino,
/// nada.
#[component]
pub(super) fn NotePins(camera: Camera, size: ViewportSize, document: Rc<MapDocument>) -> Element {
    let pins = visible_pins(camera, size, &document);
    if pins.is_empty() {
        return rsx! {};
    }
    rsx! {
        g { class: "note-pins",
            for pin in pins {
                g {
                    key: "{pin.number}",
                    class: "note-pin",
                    opacity: "{pin.opacity}",
                    transform: "translate({pin.left} {pin.top})",
                    rect {
                        class: "note-pin__body",
                        width: "{PIN_SIZE_PX}",
                        height: "{PIN_SIZE_PX}",
                        fill: pin.fill,
                    }
                    path {
                        class: "note-pin__icon",
                        d: pin.icon,
                        transform: "translate(5 5) scale(0.833)",
                    }
                    rect {
                        class: "note-pin__badge",
                        x: "{BADGE_CENTER_X_PX - pin.badge_width / 2.0}",
                        y: "{BADGE_TOP_PX}",
                        width: "{pin.badge_width}",
                        height: "{BADGE_HEIGHT_PX}",
                    }
                    text { class: "note-pin__number", x: "{BADGE_CENTER_X_PX}", y: "4", "{pin.number}" }
                }
            }
        }
    }
}

/// O número vem de todas as notas do mapa; o filtro de camada oculta vem depois.
fn visible_pins(camera: Camera, size: ViewportSize, document: &MapDocument) -> Vec<PinSvg> {
    let Ok(view) = visible_box(camera, size)
        .inspect_err(|error| tracing::warn!(%error, "notes outside the representable world"))
    else {
        return Vec::new();
    };
    let notes = numbered_notes(document).into_iter();
    notes
        .filter_map(|numbered| {
            let layer = document
                .layers()
                .iter()
                .find(|layer| layer.id() == numbered.layer)?;
            let opacity = Layer::visible(layer).then(|| layer.opacity())?;
            pin(camera, view, &numbered, opacity)
        })
        .collect()
}

/// Nota fora do mundo representável ou com o pino fora da tela fica sem pino.
fn pin(
    camera: Camera,
    view: ScreenBox,
    numbered: &NumberedNote<'_>,
    opacity: Opacity,
) -> Option<PinSvg> {
    let center = camera
        .world_to_screen(numbered.note.position)
        .inspect_err(|error| tracing::warn!(%error, "note outside the representable world"))
        .ok()?;
    let badge_width = badge_width(numbered.number);
    pin_box_touches(center, badge_width, view).then(|| PinSvg {
        left: center.x() - PIN_HALF_PX,
        top: center.y() - PIN_HALF_PX,
        opacity: opacity.get(),
        fill: numbered.note.color.to_hex(),
        icon: outline_path(numbered.note.icon.outline()),
        number: numbered.number,
        badge_width,
    })
}

/// A caixa do pino (o quadrado com o contorno, mais o selo que sai por cima e
/// pela direita) contra as células visíveis, o mesmo culling das camadas.
fn pin_box_touches(center: ScreenPoint, badge_width: f32, view: ScreenBox) -> bool {
    let body = PIN_HALF_PX + PIN_STROKE_OVERHANG_PX;
    let badge_right = BADGE_CENTER_X_PX + badge_width / 2.0 - PIN_HALF_PX;
    let right = center.x() + body.max(badge_right);
    let top = center.y() + BADGE_TOP_PX - PIN_HALF_PX;
    right > view.x
        && center.x() - body < view.x + view.width
        && center.y() + body > view.y
        && top < view.y + view.height
}

/// As células visíveis em pixels de tela.
fn visible_box(camera: Camera, size: ViewportSize) -> Result<ScreenBox, CameraError> {
    let world = visible_world(camera, size)?;
    let min = camera.world_to_screen(world.min())?;
    let max = camera.world_to_screen(world.max())?;
    Ok(ScreenBox {
        x: min.x(),
        y: min.y(),
        width: max.x() - min.x(),
        height: max.y() - min.y(),
    })
}

fn outline_path(steps: &[OutlineStep]) -> String {
    let mut path = String::new();
    for step in steps {
        // Escrever numa String não falha.
        let _ = match step {
            OutlineStep::MoveTo { x, y } => write!(path, "M{x} {y}"),
            OutlineStep::LineTo { x, y } => write!(path, "L{x} {y}"),
            OutlineStep::Close => write!(path, "Z"),
        };
    }
    path
}

/// O selo cresce com os dígitos, a partir da largura que cabe dois.
fn badge_width(number: usize) -> f32 {
    let digits = number.checked_ilog10().map_or(1, |log| log + 1);
    let digits = f32::from(u16::try_from(digits).unwrap_or(u16::MAX));
    (digits * BADGE_DIGIT_WIDTH_PX + BADGE_PADDING_PX).max(BADGE_MIN_WIDTH_PX)
}

#[cfg(test)]
mod tests;
