//! A ferramenta Selecionar numa camada de Objetos, sem UI: o objeto sob o
//! ponto, o gesto (mover, escalar pelo canto, girar pela alça redonda, caixa)
//! e as ações sobre a seleção (espelhar, duplicar, apagar). Cada gesto e cada
//! ação viram um comando só.

use daidalos_core::document::{ObjectId, PlacedObject};
use daidalos_core::geometry::{WorldPoint, WorldRect};

use crate::editor::camera::{Camera, ScreenPoint};

mod action;
mod gesture;
mod lighting;
mod tint;

pub use action::{ObjectAction, ObjectEdit};
pub use gesture::{ObjectGesture, ObjectRelease};
pub(crate) use gesture::{scaled, turned};
pub use lighting::{ObjectLightEdit, ObjectLighting};
pub use tint::{ObjectTint, TintEdit};

/// A que distância do centro de uma alça (px de tela) o clique a pega.
const HANDLE_REACH_PX: f32 = 6.0;

/// Quanto a alça redonda fica acima da caixa, em px de tela.
pub const ROTATE_HANDLE_PX: f32 = 33.0;

/// Uma alça da caixa da seleção.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::object_selection::ObjectHandle;
///
/// assert_ne!(ObjectHandle::Corner, ObjectHandle::Rotate);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectHandle {
    /// Um dos quatro cantos: escala.
    Corner,
    /// A redonda, acima da caixa: gira.
    Rotate,
}

/// Os objetos da camada ativa e os selecionados.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::object_selection::ObjectLayerSelection;
///
/// let empty = ObjectLayerSelection { objects: &[], selected: &[] };
/// assert_eq!(empty.bounds(), None);
/// ```
#[derive(Debug, Clone, Copy)]
pub struct ObjectLayerSelection<'a> {
    /// Na ordem de desenho.
    pub objects: &'a [PlacedObject],
    /// Os ids selecionados.
    pub selected: &'a [ObjectId],
}

impl<'a> ObjectLayerSelection<'a> {
    fn chosen(self) -> impl Iterator<Item = &'a PlacedObject> {
        self.objects
            .iter()
            .filter(move |object| self.selected.contains(&object.id))
    }

    /// A união das caixas das selecionadas.
    #[must_use]
    pub fn bounds(self) -> Option<WorldRect> {
        self.chosen()
            .map(PlacedObject::bounds)
            .reduce(WorldRect::union)
    }

    /// O de cima sob o ponto, respeitando o giro.
    #[must_use]
    pub fn top_at(self, point: WorldPoint) -> Option<&'a PlacedObject> {
        self.objects
            .iter()
            .rev()
            .find(|object| object.contains(point))
    }

    /// Os cantos da caixa da seleção, a partir do que é o superior esquerdo
    /// sem giro: com um objeto, a caixa girada dele; com vários, a alinhada
    /// que envolve o conjunto.
    #[must_use]
    pub fn frame_corners(self) -> Option<[WorldPoint; 4]> {
        let mut chosen = self.chosen();
        let first = chosen.next()?;
        if chosen.next().is_none() {
            return Some(first.oriented_box().corners());
        }
        let bounds = self.bounds()?;
        let (min, max) = (bounds.min(), bounds.max());
        let right = WorldPoint::new(max.x(), min.y()).ok()?;
        let left = WorldPoint::new(min.x(), max.y()).ok()?;
        Some([min, right, max, left])
    }

    /// A alça da seleção a até 6 px de tela de `at`.
    #[must_use]
    pub fn handle_under(self, camera: Camera, at: ScreenPoint) -> Option<ObjectHandle> {
        let frame = ScreenFrame::of(camera, self.frame_corners()?)?;
        let near = |(x, y): (f32, f32)| (at.x() - x).hypot(at.y() - y) <= HANDLE_REACH_PX;
        if near(frame.knob) {
            return Some(ObjectHandle::Rotate);
        }
        let corner = frame.corners.into_iter().any(near);
        corner.then_some(ObjectHandle::Corner)
    }

    /// O centro do giro e da escala: o do único objeto ou o do conjunto.
    pub(crate) fn pivot(self) -> Option<WorldPoint> {
        let mut chosen = self.chosen();
        let first = chosen.next()?;
        if chosen.next().is_none() {
            return Some(first.position);
        }
        self.bounds().map(WorldRect::center)
    }
}

/// A caixa de objetos na tela: o desenho e o acerto das alças usam a mesma.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ScreenFrame {
    /// Na ordem de [`ObjectLayerSelection::frame_corners`].
    pub(crate) corners: [(f32, f32); 4],
    /// O meio do lado de cima, de onde sai a haste.
    pub(crate) top: (f32, f32),
    /// A alça redonda, para fora do lado de cima.
    pub(crate) knob: (f32, f32),
}

impl ScreenFrame {
    /// `None` quando um canto sai do mundo representável.
    pub(crate) fn of(camera: Camera, corners: [WorldPoint; 4]) -> Option<Self> {
        let mut screen = [(0.0, 0.0); 4];
        for (slot, corner) in screen.iter_mut().zip(corners) {
            let at = camera.world_to_screen(corner).ok()?;
            *slot = (hundredths(at.x()), hundredths(at.y()));
        }
        let [first, second, third, fourth] = screen;
        let top = (first.0.midpoint(second.0), first.1.midpoint(second.1));
        let (dx, dy) = (
            top.0 - fourth.0.midpoint(third.0),
            top.1 - fourth.1.midpoint(third.1),
        );
        let length = dx.hypot(dy);
        let (ux, uy) = if length > 0.0 {
            (dx / length, dy / length)
        } else {
            (0.0, -1.0)
        };
        let knob = (
            hundredths(top.0 + ux * ROTATE_HANDLE_PX),
            hundredths(top.1 + uy * ROTATE_HANDLE_PX),
        );
        Some(Self {
            corners: screen,
            top,
            knob,
        })
    }
}

/// O seno e o cosseno não saem exatos: o SVG não precisa do ruído.
fn hundredths(value: f32) -> f32 {
    (value * 100.0).round() / 100.0
}

/// O objeto com o centro em `(x, y)`; fora do mundo, o centro fica.
fn centered(object: &PlacedObject, x: f32, y: f32) -> PlacedObject {
    let position = WorldPoint::new(x, y).unwrap_or_else(|error| {
        tracing::warn!(%error, "object outside the world");
        object.position
    });
    PlacedObject {
        position,
        ..object.clone()
    }
}

fn shifted(object: &PlacedObject, (dx, dy): (f32, f32)) -> PlacedObject {
    centered(object, object.position.x() + dx, object.position.y() + dy)
}

#[cfg(test)]
mod tests;
