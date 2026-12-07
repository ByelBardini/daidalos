//! A edição da abertura selecionada ligada ao viewport: o arraste das pontas
//! ou do meio em curso.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::Wall;
use daidalos_core::geometry::WorldPoint;
use dioxus::prelude::*;

use super::DrawPointer;
use crate::editor::map_editing::MapEditing;
use crate::editor::opening_editing::{OpeningDrag, end_under, handled_opening};
use crate::editor::wall_selection::{WallPick, WallSelection, pick_at};

/// O que o botão pegou: o arraste e, se mudou, a seleção.
fn grabbed(
    state: &MapEditing,
    mouse: DrawPointer,
    (point, margin): (WorldPoint, f32),
) -> Option<(OpeningDrag, Option<WallSelection>)> {
    let walls = state.active_walls();
    let handled = handled_opening(walls, state.wall_selection());
    let end = handled.and_then(|(wall, opening)| {
        let end = end_under(wall, opening, mouse.camera, mouse.at)?;
        Some((opening.id, end))
    });
    if let Some((id, end)) = end {
        let drag = OpeningDrag::new(walls.to_vec(), id, Some(end), point)?;
        return Some((drag, None));
    }
    let WallPick::Opening(id) = pick_at(walls, point, margin)? else {
        return None;
    };
    let selection = WallSelection {
        walls: Vec::new(),
        openings: vec![id],
    };
    let drag = OpeningDrag::new(walls.to_vec(), id, None, point)?;
    Some((drag, Some(selection)))
}

/// O arraste da abertura em curso (`Copy`).
#[derive(Clone, Copy, PartialEq)]
pub(super) struct OpeningPointer {
    drag: Signal<Option<OpeningDrag>>,
}

impl OpeningPointer {
    pub(super) fn use_new() -> Self {
        Self {
            drag: use_signal(|| None),
        }
    }

    /// Desiste do arraste; `true` se havia um.
    pub(super) fn cancel(mut self) -> bool {
        let dragging = self.drag.peek().is_some();
        if dragging {
            self.drag.set(None);
        }
        dragging
    }

    /// O botão desceu: `true` se pegou uma abertura ou uma ponta dela.
    pub(super) fn press(
        mut self,
        mut editing: Signal<Option<MapEditing>>,
        mouse: DrawPointer,
        at: (WorldPoint, f32),
    ) -> bool {
        let found = editing
            .peek()
            .as_ref()
            .and_then(|state| grabbed(state, mouse, at));
        let Some((drag, selection)) = found else {
            return false;
        };
        self.drag.set(Some(drag));
        if let (Some(selection), Some(state)) = (selection, editing.write().as_mut()) {
            state.select_walls(selection);
        }
        true
    }

    /// Estica o arraste; `false` sem arraste.
    pub(super) fn track(mut self, point: WorldPoint, snap: bool) -> bool {
        if self.drag.peek().is_none() {
            return false;
        }
        if let Some(drag) = self.drag.write().as_mut() {
            drag.drag(point, snap);
        }
        true
    }

    /// O botão subiu: um `ReplaceWalls`; `false` sem arraste.
    pub(super) fn release(mut self, mut editing: Signal<Option<MapEditing>>) -> bool {
        if self.drag.peek().is_none() {
            return false;
        }
        let walls = self.drag.take().and_then(OpeningDrag::release);
        let mut guard = editing.write();
        if let (Some(walls), Some(state)) = (walls, guard.as_mut()) {
            replace(state, walls);
        }
        true
    }

    /// As paredes que a prévia muda.
    pub(super) fn preview(self) -> Option<Vec<Wall>> {
        let guard = self.drag.read();
        let walls = guard.as_ref()?.preview();
        (!walls.is_empty()).then(|| walls.to_vec())
    }
}

fn replace(state: &mut MapEditing, walls: Vec<Wall>) {
    let Some(layer) = state.active_layer() else {
        return;
    };
    if let Err(error) = state.execute(EditCommand::ReplaceWalls { layer, walls }) {
        tracing::warn!(%error, "opening edit refused");
    }
}
