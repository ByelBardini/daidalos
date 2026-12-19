//! A ferramenta Selecionar numa camada de Objetos, sem UI: o objeto sob o
//! ponto, o gesto (mover, escalar pelo canto, girar pela alça redonda, caixa)
//! e as ações sobre a seleção (espelhar, duplicar, apagar). Cada gesto e cada
//! ação viram um comando só.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{LayerId, ObjectId, ObjectScale, PlacedObject, Rotation};
use daidalos_core::geometry::{WorldPoint, WorldRect, snap_to_grid};

use crate::editor::camera::{Camera, ScreenPoint};

mod action;
mod lighting;
mod tint;

pub use action::{ObjectAction, ObjectEdit};
pub use lighting::{ObjectLightEdit, ObjectLighting};
pub use tint::{ObjectTint, TintEdit};

/// A que distância do centro de uma alça (px de tela) o clique a pega.
const HANDLE_REACH_PX: f32 = 6.0;

/// Quanto a alça redonda fica acima da caixa, em px de tela.
pub const ROTATE_HANDLE_PX: f32 = 33.0;

/// O passo do giro preso.
const TURN_STEP_DEGREES: f32 = 15.0;

/// A faixa do [`ObjectScale`] do core.
const SCALE_LIMITS: (f32, f32) = (0.1, 10.0);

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
    fn pivot(self) -> Option<WorldPoint> {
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

/// O que o soltar do botão faz.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::object_selection::ObjectRelease;
///
/// assert_eq!(ObjectRelease::Select(Vec::new()), ObjectRelease::Select(Vec::new()));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum ObjectRelease {
    /// A seleção da caixa.
    Select(Vec<ObjectId>),
    /// Um `ReplaceObjects` com os que mudaram.
    Command(EditCommand),
}

/// O gesto em curso.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::object_selection::ObjectGesture;
///
/// assert_eq!(ObjectGesture::default(), ObjectGesture::Idle);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ObjectGesture {
    /// Nada em curso.
    #[default]
    Idle,
    /// Move todas; `anchor` é o centro da que foi pega.
    Move {
        /// Onde o botão desceu.
        start: WorldPoint,
        /// O centro que vai ao grid.
        anchor: WorldPoint,
        /// O deslocamento atual.
        delta: (f32, f32),
    },
    /// Escala uniforme em torno de `pivot`.
    Scale {
        /// O centro.
        pivot: WorldPoint,
        /// A distância do centro ao ponto do aperto.
        reach: f32,
        /// O fator atual.
        factor: f32,
    },
    /// Giro em torno de `pivot`.
    Turn {
        /// O centro.
        pivot: WorldPoint,
        /// O ângulo do ponto do aperto, em graus.
        from: f32,
        /// O giro atual, em graus.
        degrees: f32,
    },
    /// A caixa de seleção.
    Marquee {
        /// Onde o botão desceu.
        start: WorldPoint,
        /// O canto oposto.
        end: WorldPoint,
        /// Shift: soma à seleção.
        add: bool,
    },
}

fn distance(a: WorldPoint, b: WorldPoint) -> f32 {
    (a.x() - b.x()).hypot(a.y() - b.y())
}

fn angle(center: WorldPoint, point: WorldPoint) -> f32 {
    (point.y() - center.y())
        .atan2(point.x() - center.x())
        .to_degrees()
}

/// A seleção depois do clique em `hit`; `None` quando ela não muda.
fn clicked(selected: &[ObjectId], hit: ObjectId, shift: bool) -> Option<Vec<ObjectId>> {
    let had = selected.contains(&hit);
    if !shift {
        return (!had).then(|| vec![hit]);
    }
    let mut next = selected.to_vec();
    if had {
        next.retain(|id| *id != hit);
    } else {
        next.push(hit);
    }
    Some(next)
}

impl ObjectGesture {
    /// O botão desceu em `point`, sobre a alça `handle`, um objeto ou o vazio.
    /// Devolve o gesto e, quando muda, a seleção nova.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::object_selection::{ObjectGesture, ObjectLayerSelection};
    /// use daidalos_core::geometry::WorldPoint;
    ///
    /// let layer = ObjectLayerSelection { objects: &[], selected: &[] };
    /// let (gesture, _) = ObjectGesture::press(layer, WorldPoint::new(0.0, 0.0)?, None, false);
    /// assert!(gesture.marquee().is_some());
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    #[must_use]
    pub fn press(
        layer: ObjectLayerSelection<'_>,
        point: WorldPoint,
        handle: Option<ObjectHandle>,
        shift: bool,
    ) -> (Self, Option<Vec<ObjectId>>) {
        if let (Some(handle), Some(pivot)) = (handle, layer.pivot()) {
            return (Self::grabbing(handle, pivot, point), None);
        }
        let Some(hit) = layer.top_at(point) else {
            let marquee = Self::Marquee {
                start: point,
                end: point,
                add: shift,
            };
            return (marquee, (!shift).then(Vec::new));
        };
        let next = clicked(layer.selected, hit.id, shift);
        if shift && layer.selected.contains(&hit.id) {
            return (Self::Idle, next);
        }
        let moving = Self::Move {
            start: point,
            anchor: hit.position,
            delta: (0.0, 0.0),
        };
        (moving, next)
    }

    fn grabbing(handle: ObjectHandle, pivot: WorldPoint, point: WorldPoint) -> Self {
        match handle {
            ObjectHandle::Corner => Self::Scale {
                pivot,
                reach: distance(pivot, point),
                factor: 1.0,
            },
            ObjectHandle::Rotate => Self::Turn {
                pivot,
                from: angle(pivot, point),
                degrees: 0.0,
            },
        }
    }

    /// O cursor foi a `point`. `snap` leva o centro ao meio da célula;
    /// `free` (Alt) solta o giro dos passos de 15°.
    pub fn drag(&mut self, point: WorldPoint, snap: bool, free: bool) {
        match self {
            Self::Idle => {}
            Self::Move {
                start,
                anchor,
                delta,
            } => *delta = moved_by(*anchor, *start, point, snap),
            Self::Scale {
                pivot,
                reach,
                factor,
            } => {
                if *reach > 0.0 {
                    *factor = distance(*pivot, point) / *reach;
                }
            }
            Self::Turn {
                pivot,
                from,
                degrees,
            } => {
                let turned = angle(*pivot, point) - *from;
                *degrees = if free {
                    turned
                } else {
                    (turned / TURN_STEP_DEGREES).round() * TURN_STEP_DEGREES
                };
            }
            Self::Marquee { end, .. } => *end = point,
        }
    }

    /// A caixa de seleção em arraste.
    #[must_use]
    pub fn marquee(&self) -> Option<WorldRect> {
        match *self {
            Self::Marquee { start, end, .. } => Some(WorldRect::from_corners(start, end)),
            _ => None,
        }
    }

    /// As selecionadas como ficariam agora; `None` quando nada mudou.
    #[must_use]
    pub fn preview(&self, layer: ObjectLayerSelection<'_>) -> Option<Vec<PlacedObject>> {
        let changed: Vec<PlacedObject> = match *self {
            Self::Move { delta, .. } if delta != (0.0, 0.0) => layer
                .chosen()
                .map(|object| shifted(object, delta))
                .collect(),
            Self::Scale { pivot, factor, .. } => scaled(layer, pivot, factor),
            Self::Turn { pivot, degrees, .. } if degrees != 0.0 => layer
                .chosen()
                .map(|object| turned(object, pivot, degrees))
                .collect(),
            _ => return None,
        };
        let same = changed.iter().eq(layer.chosen());
        (!same).then_some(changed)
    }

    /// O botão subiu: a seleção da caixa ou o comando do gesto; sem mudança,
    /// `None` (nenhum passo de undo).
    #[must_use]
    pub fn release(
        self,
        layer_id: LayerId,
        layer: ObjectLayerSelection<'_>,
    ) -> Option<ObjectRelease> {
        if let Self::Marquee { start, end, add } = self {
            return (start != end).then(|| ObjectRelease::Select(boxed(layer, start, end, add)));
        }
        let objects = self.preview(layer)?;
        Some(ObjectRelease::Command(EditCommand::ReplaceObjects {
            layer: layer_id,
            objects,
        }))
    }
}

/// O deslocamento de `start` a `point`; com snap, o que leva `anchor` ao meio
/// da célula.
fn moved_by(anchor: WorldPoint, start: WorldPoint, point: WorldPoint, snap: bool) -> (f32, f32) {
    let raw = (point.x() - start.x(), point.y() - start.y());
    if !snap || raw == (0.0, 0.0) {
        return raw;
    }
    match anchor.offset(raw.0, raw.1).and_then(snap_to_grid) {
        Ok(target) => (target.x() - anchor.x(), target.y() - anchor.y()),
        Err(error) => {
            tracing::warn!(%error, "object move outside the world");
            (0.0, 0.0)
        }
    }
}

fn boxed(
    layer: ObjectLayerSelection<'_>,
    start: WorldPoint,
    end: WorldPoint,
    add: bool,
) -> Vec<ObjectId> {
    let area = WorldRect::from_corners(start, end);
    let mut ids = if add {
        layer.selected.to_vec()
    } else {
        Vec::new()
    };
    for object in layer.objects {
        if object.bounds().intersects(area) && !ids.contains(&object.id) {
            ids.push(object.id);
        }
    }
    ids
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

/// O fator preso para que nenhuma escala do conjunto saia da faixa (o conjunto
/// não se deforma) e cada centro afastado de `pivot` na mesma medida.
fn scaled(layer: ObjectLayerSelection<'_>, pivot: WorldPoint, factor: f32) -> Vec<PlacedObject> {
    let (min, max) = SCALE_LIMITS;
    let scales = || layer.chosen().map(|object| object.scale.get());
    let lowest = scales().map(|scale| min / scale).fold(0.0, f32::max);
    let highest = scales().map(|scale| max / scale).fold(f32::MAX, f32::min);
    let factor = factor.max(lowest).min(highest);
    layer
        .chosen()
        .map(|object| {
            let x = pivot.x() + (object.position.x() - pivot.x()) * factor;
            let y = pivot.y() + (object.position.y() - pivot.y()) * factor;
            let mut next = centered(object, x, y);
            let scale = (object.scale.get() * factor).clamp(min, max);
            next.scale = ObjectScale::new(scale).unwrap_or(object.scale);
            next
        })
        .collect()
}

fn turned(object: &PlacedObject, pivot: WorldPoint, degrees: f32) -> PlacedObject {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let dx = object.position.x() - pivot.x();
    let dy = object.position.y() - pivot.y();
    let x = pivot.x() + dx * cos - dy * sin;
    let y = pivot.y() + dx * sin + dy * cos;
    let mut next = centered(object, x, y);
    let rotation = object.rotation.degrees() + degrees;
    next.rotation = Rotation::new(rotation).unwrap_or(object.rotation);
    next
}

#[cfg(test)]
mod tests;
