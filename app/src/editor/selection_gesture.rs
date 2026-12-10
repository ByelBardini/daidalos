//! O gesto da ferramenta Selecionar, sem UI: clique pega a forma de cima da
//! camada ativa (Shift soma ou tira), arrastar move a seleção, as 8 alças da
//! caixa da seleção redimensionam e o arraste no vazio seleciona em caixa.
//! Recebe pontos do mundo; a distância de tela das alças sai da [`Camera`].
//! Mover e redimensionar viram um `ReplaceShapes` só (um passo de undo). Só
//! as formas entram: traço e célula são tinta e ficam fora da seleção.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{AreaFill, LayerId, ShapeId};
use daidalos_core::geometry::{ShapeGeometry, WorldError, WorldPoint, WorldRect, snap_to_grid};
use dioxus::prelude::Key;

use crate::editor::camera::{Camera, ScreenPoint};

mod handle;

use handle::Edge;
pub use handle::{SelectionCursor, SelectionHandle};

/// Até quantos pixels de tela do centro da alça o clique a pega.
pub const HANDLE_REACH_PX: f32 = 6.0;

/// O menor lado, em células, da caixa redimensionada.
pub const MIN_SELECTION_SIDE: f32 = 0.5;

/// As formas da camada ativa (de baixo para cima) e a seleção dela.
#[derive(Debug, Clone, Copy)]
pub struct LayerSelection<'layer> {
    /// As formas da camada ativa, na ordem de desenho.
    pub shapes: &'layer [AreaFill],
    /// Os ids selecionados.
    pub selected: &'layer [ShapeId],
}

impl<'layer> LayerSelection<'layer> {
    fn forms(self) -> impl DoubleEndedIterator<Item = &'layer AreaFill> {
        self.shapes
            .iter()
            .filter(|item| item.geometry().shape().is_some())
    }

    fn chosen(self) -> impl Iterator<Item = &'layer AreaFill> {
        self.forms()
            .filter(move |shape| self.selected.contains(&shape.id()))
    }

    /// A caixa da seleção: a união das caixas das formas selecionadas; sem
    /// seleção, `None`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::selection_gesture::LayerSelection;
    ///
    /// let empty = LayerSelection { shapes: &[], selected: &[] };
    /// assert_eq!(empty.bounds(), None);
    /// ```
    #[must_use]
    pub fn bounds(self) -> Option<WorldRect> {
        self.chosen().map(AreaFill::bounds).reduce(WorldRect::union)
    }

    /// A forma de cima que pinta `point` (de trás para a frente): o buraco
    /// que a borracha abriu não a pega.
    #[must_use]
    pub fn topmost_at(self, point: WorldPoint) -> Option<ShapeId> {
        let hit = self.forms().rev().find(|shape| shape.paints(point));
        hit.map(AreaFill::id)
    }

    /// A alça da caixa da seleção a até [`HANDLE_REACH_PX`] de `at` na tela
    /// (a mais perto); sem seleção ou longe, `None`.
    #[must_use]
    pub fn handle_under(self, camera: Camera, at: ScreenPoint) -> Option<SelectionHandle> {
        let bounds = self.bounds()?;
        let distance = |handle: SelectionHandle| {
            let world = handle.position(bounds).ok()?;
            let screen = camera.world_to_screen(world).ok()?;
            Some((screen.x() - at.x()).hypot(screen.y() - at.y()))
        };
        SelectionHandle::ALL
            .into_iter()
            .filter_map(|handle| distance(handle).map(|px| (handle, px)))
            .filter(|&(_, px)| px <= HANDLE_REACH_PX)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(handle, _)| handle)
    }

    /// O cursor parado em `point` (com `handle` sob ele, se há): alça →
    /// redimensionar; forma selecionada de cima → mover.
    #[must_use]
    pub fn hover_cursor(
        self,
        point: WorldPoint,
        handle: Option<SelectionHandle>,
    ) -> Option<SelectionCursor> {
        if let Some(handle) = handle {
            return Some(SelectionCursor::Resize(handle));
        }
        let top = self.topmost_at(point)?;
        self.selected
            .contains(&top)
            .then_some(SelectionCursor::Move)
    }
}

/// O gesto em curso da ferramenta Selecionar.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::selection_gesture::{LayerSelection, SelectionGesture};
/// use daidalos_core::geometry::WorldPoint;
///
/// let empty = LayerSelection { shapes: &[], selected: &[] };
/// let (gesture, _) = SelectionGesture::press(empty, WorldPoint::new(0.0, 0.0)?, None, false);
/// assert!(gesture.marquee().is_some());
/// # Ok::<(), daidalos_core::geometry::WorldError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum SelectionGesture {
    /// Nenhum botão apertado.
    #[default]
    Idle,
    /// Arrastando a seleção: o ponto do início e o deslocamento até agora.
    Moving {
        /// Onde o botão desceu.
        start: WorldPoint,
        /// O deslocamento em células (com snap, múltiplo de 0,5).
        delta: (f32, f32),
    },
    /// Arrastando uma alça: a caixa do início e a de agora.
    Resizing {
        /// A alça.
        handle: SelectionHandle,
        /// A caixa da seleção quando o botão desceu.
        start_bounds: WorldRect,
        /// A caixa de agora.
        bounds: WorldRect,
    },
    /// Arrastando a caixa de seleção no vazio.
    BoxSelecting {
        /// Onde o botão desceu.
        start: WorldPoint,
        /// Onde o cursor está.
        end: WorldPoint,
        /// Com Shift: soma à seleção.
        additive: bool,
    },
}

/// O que soltar o botão faz.
#[derive(Debug, Clone, PartialEq)]
pub enum SelectionRelease {
    /// Mover ou redimensionar: o comando que troca as formas.
    Command(EditCommand),
    /// A seleção em caixa: a seleção nova.
    Select(Vec<ShapeId>),
}

impl SelectionGesture {
    /// O botão esquerdo desceu em `point`; `handle` é a alça sob ele (da
    /// [`LayerSelection::handle_under`]). Devolve o gesto e, se a seleção
    /// mudou, a nova.
    #[must_use]
    pub fn press(
        layer: LayerSelection<'_>,
        point: WorldPoint,
        handle: Option<SelectionHandle>,
        shift: bool,
    ) -> (Self, Option<Vec<ShapeId>>) {
        if let Some((handle, start_bounds)) = handle.zip(layer.bounds()) {
            let resizing = Self::Resizing {
                handle,
                start_bounds,
                bounds: start_bounds,
            };
            return (resizing, None);
        }
        let Some(hit) = layer.topmost_at(point) else {
            let cleared = (!shift && !layer.selected.is_empty()).then(Vec::new);
            let boxing = Self::BoxSelecting {
                start: point,
                end: point,
                additive: shift,
            };
            return (boxing, cleared);
        };
        let moving = Self::Moving {
            start: point,
            delta: (0.0, 0.0),
        };
        (moving, picked(layer.selected, hit, shift))
    }

    /// O cursor foi a `point`; `snap` é o snap efetivo e `shift` mantém a
    /// proporção nas alças de canto.
    ///
    /// # Errors
    ///
    /// [`WorldError`] quando o ponto com snap ou a caixa saem do alcance de
    /// `f32`; o gesto fica como estava.
    pub fn drag(&mut self, point: WorldPoint, snap: bool, shift: bool) -> Result<(), WorldError> {
        match self {
            Self::Idle => {}
            Self::Moving { start, delta } => *delta = moved_delta(*start, point, snap)?,
            Self::Resizing {
                handle,
                start_bounds,
                bounds,
            } => {
                let target = if snap { snap_to_grid(point)? } else { point };
                let keep_ratio = shift && handle.is_corner();
                *bounds = resized(*start_bounds, *handle, target, keep_ratio)?;
            }
            Self::BoxSelecting { end, .. } => *end = point,
        }
        Ok(())
    }

    /// A caixa de seleção em arraste, para o overlay.
    #[must_use]
    pub fn marquee(&self) -> Option<WorldRect> {
        match *self {
            Self::BoxSelecting { start, end, .. } => Some(WorldRect::from_corners(start, end)),
            Self::Idle | Self::Moving { .. } | Self::Resizing { .. } => None,
        }
    }

    /// O cursor que o gesto impõe enquanto dura.
    #[must_use]
    pub const fn cursor(&self) -> Option<SelectionCursor> {
        match *self {
            Self::Moving { .. } => Some(SelectionCursor::Move),
            Self::Resizing { handle, .. } => Some(SelectionCursor::Resize(handle)),
            Self::Idle | Self::BoxSelecting { .. } => None,
        }
    }

    /// Cada forma selecionada como fica durante mover ou redimensionar; sem mudança, sem seleção ou geometria recusada pelo
    /// core, `None`.
    #[must_use]
    pub fn preview(&self, layer: LayerSelection<'_>) -> Option<Vec<AreaFill>> {
        let changed = |map: &dyn Fn(&ShapeGeometry) -> Option<ShapeGeometry>| {
            let changes: Option<Vec<_>> = layer
                .chosen()
                .map(|item| item.moved_to(map(item.geometry().shape()?)?).ok())
                .collect();
            changes.filter(|changes| !changes.is_empty())
        };
        match *self {
            Self::Moving {
                delta: (dx, dy), ..
            } if dx != 0.0 || dy != 0.0 => changed(&|geometry| geometry.translated(dx, dy).ok()),
            Self::Resizing {
                start_bounds,
                bounds,
                ..
            } if bounds != start_bounds => {
                changed(&|geometry| geometry.fitted(start_bounds, bounds).ok())
            }
            _ => None,
        }
    }

    /// O botão subiu: o comando de mover/redimensionar na camada `layer_id`,
    /// ou a seleção nova da caixa; nada mudou → `None`.
    #[must_use]
    pub fn release(
        &self,
        layer_id: LayerId,
        layer: LayerSelection<'_>,
    ) -> Option<SelectionRelease> {
        if let Self::BoxSelecting {
            start,
            end,
            additive,
        } = *self
        {
            return boxed(layer, WorldRect::from_corners(start, end), additive);
        }
        let shapes = self.preview(layer)?;
        Some(SelectionRelease::Command(EditCommand::ReplaceShapes {
            layer: layer_id,
            shapes,
        }))
    }
}

/// A seleção depois do clique na forma `hit`; sem mudança, `None`.
fn picked(selected: &[ShapeId], hit: ShapeId, shift: bool) -> Option<Vec<ShapeId>> {
    let inside = selected.contains(&hit);
    if !shift {
        return (!inside).then(|| vec![hit]);
    }
    let mut next: Vec<ShapeId> = selected.iter().copied().filter(|id| *id != hit).collect();
    if !inside {
        next.push(hit);
    }
    Some(next)
}

/// O deslocamento de `start` a `point`; com snap, arredondado a 0,5 célula
/// pela mesma régua do snap dos pontos.
pub(super) fn moved_delta(
    start: WorldPoint,
    point: WorldPoint,
    snap: bool,
) -> Result<(f32, f32), WorldError> {
    let raw = WorldPoint::new(point.x() - start.x(), point.y() - start.y())?;
    let delta = if snap { snap_to_grid(raw)? } else { raw };
    Ok((delta.x(), delta.y()))
}

/// Um eixo da caixa com a alça em `edge` seguindo `to`; o lado oposto fica
/// e o lado não passa de [`MIN_SELECTION_SIDE`].
fn moved_axis(min: f32, max: f32, edge: Edge, to: f32) -> (f32, f32) {
    match edge {
        Edge::Min => (to.min(max - MIN_SELECTION_SIDE), max),
        Edge::Mid => (min, max),
        Edge::Max => (min, to.max(min + MIN_SELECTION_SIDE)),
    }
}

/// A caixa `start` com a alça `handle` levada a `to`.
fn resized(
    start: WorldRect,
    handle: SelectionHandle,
    to: WorldPoint,
    keep_ratio: bool,
) -> Result<WorldRect, WorldError> {
    let (ex, ey) = handle.edges();
    let (min, max) = (start.min(), start.max());
    let (x0, x1) = moved_axis(min.x(), max.x(), ex, to.x());
    let (y0, y1) = moved_axis(min.y(), max.y(), ey, to.y());
    if !keep_ratio {
        return Ok(WorldRect::from_corners(
            WorldPoint::new(x0, y0)?,
            WorldPoint::new(x1, y1)?,
        ));
    }
    let scale = ((x1 - x0) / start.width()).max((y1 - y0) / start.height());
    let (x0, x1) = scaled_axis(min.x(), max.x(), ex, start.width() * scale);
    let (y0, y1) = scaled_axis(min.y(), max.y(), ey, start.height() * scale);
    Ok(WorldRect::from_corners(
        WorldPoint::new(x0, y0)?,
        WorldPoint::new(x1, y1)?,
    ))
}

/// Um eixo com o lado `side`, preso no lado oposto à alça.
fn scaled_axis(min: f32, max: f32, edge: Edge, side: f32) -> (f32, f32) {
    match edge {
        Edge::Min => (max - side, max),
        Edge::Mid => (min, max),
        Edge::Max => (min, min + side),
    }
}

/// A seleção da caixa `area`: as formas cuja caixa a toca; `additive` soma à
/// seleção de antes. Caixa de um ponto só (clique no vazio) → `None`.
fn boxed(layer: LayerSelection<'_>, area: WorldRect, additive: bool) -> Option<SelectionRelease> {
    if area.width() == 0.0 && area.height() == 0.0 {
        return None;
    }
    let mut next: Vec<ShapeId> = if additive {
        layer.selected.to_vec()
    } else {
        Vec::new()
    };
    let touched = layer
        .forms()
        .filter(|shape| shape.bounds().intersects(area));
    for shape in touched {
        if !next.contains(&shape.id()) {
            next.push(shape.id());
        }
    }
    Some(SelectionRelease::Select(next))
}

/// O que uma tecla faz com a seleção.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionKey {
    /// Del ou Backspace: apaga as selecionadas.
    Delete,
    /// Esc: limpa a seleção.
    Clear,
}

/// A tecla da seleção: Del/Backspace apagam, Esc limpa; outra → `None`.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::selection_gesture::{SelectionKey, selection_key};
/// use dioxus::prelude::Key;
///
/// assert_eq!(selection_key(&Key::Delete), Some(SelectionKey::Delete));
/// assert_eq!(selection_key(&Key::Enter), None);
/// ```
#[must_use]
pub fn selection_key(key: &Key) -> Option<SelectionKey> {
    match key {
        Key::Delete | Key::Backspace => Some(SelectionKey::Delete),
        Key::Escape => Some(SelectionKey::Clear),
        _ => None,
    }
}

/// O comando que apaga a seleção da camada `layer`; sem seleção, `None`.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::selection_gesture::remove_selected;
/// use daidalos_core::document::LayerId;
///
/// assert_eq!(remove_selected(LayerId::FIRST, &[]), None);
/// ```
#[must_use]
pub fn remove_selected(layer: LayerId, selected: &[ShapeId]) -> Option<EditCommand> {
    (!selected.is_empty()).then(|| EditCommand::RemoveShapes {
        layer,
        ids: selected.to_vec(),
    })
}

#[cfg(test)]
mod tests;
