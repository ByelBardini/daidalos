//! O gesto de marcar a área de exportação, sem UI: arrastar cria o retângulo,
//! as 8 alças ajustam, sempre em células inteiras (o snap não vale aqui), com
//! 1 a 1000 células de lado.

use daidalos_core::document::ExportArea;
use daidalos_core::geometry::{CellCoord, WorldPoint, WorldRect};

use crate::editor::camera::{Camera, ScreenPoint};
use crate::editor::selection_gesture::{HANDLE_REACH_PX, SelectionHandle};

/// Quanto o cursor anda, em pixels, antes de o clique virar arraste.
const DRAG_THRESHOLD_PX: f32 = 3.0;

/// O maior lado que [`ExportArea`] aceita.
const MAX_CELLS: i64 = 1000;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Drag {
    Create {
        anchor: WorldPoint,
        before: Option<ExportArea>,
        moved: bool,
    },
    Resize {
        handle: SelectionHandle,
        before: ExportArea,
    },
}

/// A área em marcação: o retângulo de agora e o arraste em curso.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::camera::{Camera, ScreenPoint};
/// use daidalos_app::editor::export_area_gesture::ExportAreaDraft;
/// use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
///
/// let camera = Camera::new(WorldPoint::new(0.0, 0.0)?, PixelsPerCell::DEFAULT);
/// let mut draft = ExportAreaDraft::new(None);
/// draft.press(camera, ScreenPoint::new(28.0, 28.0)?);
/// draft.track(camera, ScreenPoint::new(224.0, 147.0)?);
/// draft.release();
/// let area = draft.area().expect("a dragged area");
/// assert_eq!((area.columns(), area.rows()), (4, 3));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExportAreaDraft {
    area: Option<ExportArea>,
    drag: Option<Drag>,
    hover: Option<SelectionHandle>,
}

impl ExportAreaDraft {
    /// Começa da área que o mapa já tem (`None` sem ela).
    #[must_use]
    pub const fn new(area: Option<ExportArea>) -> Self {
        Self {
            area,
            drag: None,
            hover: None,
        }
    }

    /// O retângulo de agora.
    #[must_use]
    pub const fn area(&self) -> Option<ExportArea> {
        self.area
    }

    /// Se há um arraste em curso.
    #[must_use]
    pub const fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// A alça sob o cursor ou em arraste.
    #[must_use]
    pub const fn handle(&self) -> Option<SelectionHandle> {
        match self.drag {
            Some(Drag::Resize { handle, .. }) => Some(handle),
            Some(Drag::Create { .. }) => None,
            None => self.hover,
        }
    }

    /// Botão esquerdo em `at`: numa alça, redimensiona; fora dela, começa outro
    /// retângulo.
    pub fn press(&mut self, camera: Camera, at: ScreenPoint) {
        let held = self
            .area
            .and_then(|before| handle_under(before, camera, at).map(|handle| (handle, before)));
        if let Some((handle, before)) = held {
            self.drag = Some(Drag::Resize { handle, before });
            return;
        }
        let Some(anchor) = world(camera, at) else {
            return;
        };
        self.drag = Some(Drag::Create {
            anchor,
            before: self.area,
            moved: false,
        });
    }

    /// O cursor passou por `at`.
    pub fn track(&mut self, camera: Camera, at: ScreenPoint) {
        match self.drag {
            None => {
                self.hover = self.area.and_then(|area| handle_under(area, camera, at));
            }
            Some(Drag::Resize { handle, before }) => {
                let resized = world(camera, at).and_then(|to| resized(before, handle, to));
                self.area = resized.or(self.area);
            }
            Some(Drag::Create {
                anchor,
                before,
                moved,
            }) => {
                let moved = moved || left_the_click(camera, anchor, at);
                self.drag = Some(Drag::Create {
                    anchor,
                    before,
                    moved,
                });
                let spanned = world(camera, at).filter(|_| moved);
                self.area = spanned.and_then(|to| spanning(anchor, to)).or(self.area);
            }
        }
    }

    /// Solta o botão: o retângulo fica.
    pub fn release(&mut self) {
        self.drag = None;
    }

    /// Desiste do arraste e volta à área de antes; `false` sem arraste.
    pub fn cancel_drag(&mut self) -> bool {
        match self.drag.take() {
            Some(Drag::Create { before, .. }) => self.area = before,
            Some(Drag::Resize { before, .. }) => self.area = Some(before),
            None => return false,
        }
        true
    }
}

fn world(camera: Camera, at: ScreenPoint) -> Option<WorldPoint> {
    camera
        .screen_to_world(at)
        .inspect_err(|error| tracing::warn!(%error, "export area point outside the world"))
        .ok()
}

fn left_the_click(camera: Camera, anchor: WorldPoint, at: ScreenPoint) -> bool {
    camera
        .world_to_screen(anchor)
        .is_ok_and(|from| (from.x() - at.x()).hypot(from.y() - at.y()) > DRAG_THRESHOLD_PX)
}

/// A alça de `area` a até [`HANDLE_REACH_PX`] de `at` (a mais perto).
fn handle_under(area: ExportArea, camera: Camera, at: ScreenPoint) -> Option<SelectionHandle> {
    let bounds = area.bounds();
    let distance = |handle: SelectionHandle| {
        let screen = camera.world_to_screen(handle.position(bounds).ok()?).ok()?;
        let pixels = (screen.x() - at.x()).hypot(screen.y() - at.y());
        (pixels <= HANDLE_REACH_PX).then_some((handle, pixels))
    };
    SelectionHandle::ALL
        .into_iter()
        .filter_map(distance)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(handle, _)| handle)
}

/// As linhas do grid que cercam a área: esquerda, topo, direita e base.
#[derive(Debug, Clone, Copy)]
struct Edges {
    left: i64,
    top: i64,
    right: i64,
    bottom: i64,
}

impl Edges {
    fn of(area: ExportArea) -> Self {
        let (left, top) = (i64::from(area.origin().x()), i64::from(area.origin().y()));
        Self {
            left,
            top,
            right: left + i64::from(area.columns()),
            bottom: top + i64::from(area.rows()),
        }
    }

    /// `None` fora do alcance das células.
    fn area(self) -> Option<ExportArea> {
        let origin = CellCoord::new(
            i32::try_from(self.left).ok()?,
            i32::try_from(self.top).ok()?,
        );
        let columns = u32::try_from(self.right - self.left).ok()?;
        let rows = u32::try_from(self.bottom - self.top).ok()?;
        ExportArea::new(origin, columns, rows).ok()
    }
}

/// As células inteiras entre a âncora e o cursor, com o corte em 1000 do lado
/// do cursor.
fn spanning(anchor: WorldPoint, to: WorldPoint) -> Option<ExportArea> {
    let rect = WorldRect::from_corners(anchor, to);
    let first = CellCoord::containing(rect.min()).ok()?;
    // O teto é o piso do ponto espelhado, com o sinal trocado.
    let mirrored = WorldPoint::new(-rect.max().x(), -rect.max().y()).ok()?;
    let end = CellCoord::containing(mirrored).ok()?;
    let side = |low: i32, mirrored_end: i32, backwards: bool| {
        let low = i64::from(low);
        let high = (-i64::from(mirrored_end)).max(low + 1);
        match (high - low > MAX_CELLS, backwards) {
            (false, _) => (low, high),
            (true, false) => (low, low + MAX_CELLS),
            (true, true) => (high - MAX_CELLS, high),
        }
    };
    let (left, right) = side(first.x(), end.x(), to.x() < anchor.x());
    let (top, bottom) = side(first.y(), end.y(), to.y() < anchor.y());
    Edges {
        left,
        top,
        right,
        bottom,
    }
    .area()
}

/// `before` com os lados da alça na linha do grid mais perto de `to`, sem
/// passar do lado oposto nem de 1000 células.
fn resized(before: ExportArea, handle: SelectionHandle, to: WorldPoint) -> Option<ExportArea> {
    use SelectionHandle as Handle;
    // A célula de `to + 0,5` é a linha mais perto.
    let shifted = WorldPoint::new(to.x() + 0.5, to.y() + 0.5).ok()?;
    let line = CellCoord::containing(shifted).ok()?;
    let (x, y) = (i64::from(line.x()), i64::from(line.y()));
    let mut edges = Edges::of(before);
    let low = |at: i64, high: i64| at.clamp(high - MAX_CELLS, high - 1);
    let high = |at: i64, low: i64| at.clamp(low + 1, low + MAX_CELLS);
    match handle {
        Handle::TopLeft | Handle::Left | Handle::BottomLeft => edges.left = low(x, edges.right),
        Handle::TopRight | Handle::Right | Handle::BottomRight => edges.right = high(x, edges.left),
        Handle::Top | Handle::Bottom => {}
    }
    match handle {
        Handle::TopLeft | Handle::Top | Handle::TopRight => edges.top = low(y, edges.bottom),
        Handle::BottomLeft | Handle::Bottom | Handle::BottomRight => {
            edges.bottom = high(y, edges.top);
        }
        Handle::Left | Handle::Right => {}
    }
    edges.area()
}

#[cfg(test)]
mod tests;
