//! A edição de vértices ligada ao viewport: o arraste em curso, o ponto
//! clicado (que o Del apaga) e a recusa que o rodapé mostra.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{Wall, WallId};
use daidalos_core::geometry::WorldPoint;
use dioxus::prelude::*;

use super::DrawPointer;
use crate::editor::map_editing::MapEditing;
use crate::editor::vertex_editing::{
    VertexDrag, VertexRefusal, handled_wall, split_at, vertex_under, without_vertex,
};

/// O ponto clicado, válido só na revisão em que foi clicado.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Picked {
    revision: u64,
    wall: WallId,
    index: usize,
}

/// Os sinais da edição de vértices (`Copy`).
#[derive(Clone, Copy, PartialEq)]
pub(super) struct VertexPointer {
    drag: Signal<Option<VertexDrag>>,
    picked: Signal<Option<Picked>>,
    refused: Signal<Option<(u64, VertexRefusal)>>,
}

/// Aplica a parede nova ou guarda a recusa para o rodapé.
fn commit(
    state: &mut MapEditing,
    outcome: Result<Option<Wall>, VertexRefusal>,
) -> Option<(u64, VertexRefusal)> {
    let wall = match outcome {
        Ok(wall) => wall?,
        Err(refusal) => return Some((state.revision(), refusal)),
    };
    replace(state, wall);
    None
}

fn replace(state: &mut MapEditing, wall: Wall) {
    let Some(layer) = state.active_layer() else {
        return;
    };
    let walls = vec![wall];
    if let Err(error) = state.execute(EditCommand::ReplaceWalls { layer, walls }) {
        tracing::warn!(%error, "vertex edit refused");
    }
}

impl VertexPointer {
    pub(super) fn use_new() -> Self {
        Self {
            drag: use_signal(|| None),
            picked: use_signal(|| None),
            refused: use_signal(|| None),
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

    /// O botão desceu: `true` se pegou um vértice da parede com alças.
    pub(super) fn press(mut self, editing: Signal<Option<MapEditing>>, mouse: DrawPointer) -> bool {
        self.forget();
        let found = editing.peek().as_ref().and_then(|state| {
            let wall = handled_wall(state.active_walls(), state.wall_selection())?;
            let index = vertex_under(wall, mouse.camera, mouse.at)?;
            Some((state.revision(), wall.clone(), index))
        });
        let Some((revision, wall, index)) = found else {
            return false;
        };
        self.picked.set(Some(Picked {
            revision,
            wall: wall.id(),
            index,
        }));
        self.drag.set(Some(VertexDrag::new(wall, index)));
        true
    }

    fn forget(mut self) {
        if self.picked.peek().is_some() {
            self.picked.set(None);
        }
        if self.refused.peek().is_some() {
            self.refused.set(None);
        }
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

    /// O botão subiu: grava o ponto ou a recusa; `false` sem arraste.
    pub(super) fn release(mut self, mut editing: Signal<Option<MapEditing>>) -> bool {
        if self.drag.peek().is_none() {
            return false;
        }
        let Some(drag) = self.drag.take() else {
            return false;
        };
        let mut guard = editing.write();
        let Some(state) = guard.as_mut() else {
            return true;
        };
        let refused = commit(state, drag.release());
        self.refused.set(refused);
        true
    }

    /// O duplo clique: divide o segmento da parede com alças.
    pub(super) fn split(
        mut self,
        mut editing: Signal<Option<MapEditing>>,
        (point, margin): (WorldPoint, f32),
    ) {
        let split = editing.peek().as_ref().and_then(|state| {
            let wall = handled_wall(state.active_walls(), state.wall_selection())?;
            split_at(wall, point, margin)
        });
        let mut guard = editing.write();
        let (Some(split), Some(state)) = (split, guard.as_mut()) else {
            return;
        };
        let refused = commit(state, split.map(Some));
        self.refused.set(refused);
    }

    /// Del com um ponto clicado: apaga o ponto; `false` sem ponto.
    pub(super) fn remove(mut self, state: &mut MapEditing) -> bool {
        let Some(index) = self.picked_in(state) else {
            return false;
        };
        let Some(wall) = handled_wall(state.active_walls(), state.wall_selection()) else {
            return false;
        };
        let removed = without_vertex(wall, index).map(Some);
        let refused = commit(state, removed);
        if refused.is_none() {
            self.picked.set(None);
        }
        self.refused.set(refused);
        true
    }

    /// O índice do ponto clicado, se ainda é da parede com alças.
    fn picked_in(self, state: &MapEditing) -> Option<usize> {
        let picked = (*self.picked.peek())?;
        let wall = handled_wall(state.active_walls(), state.wall_selection())?;
        let same = picked.revision == state.revision() && picked.wall == wall.id();
        same.then_some(picked.index)
    }

    /// A parede da prévia do arraste.
    pub(super) fn preview(self) -> Option<Wall> {
        self.drag.read().as_ref().map(|drag| drag.preview().clone())
    }

    /// O índice a destacar.
    pub(super) fn highlighted(self, state: &MapEditing) -> Option<usize> {
        let picked = (*self.picked.read())?;
        (picked.revision == state.revision()).then_some(picked.index)
    }

    /// A recusa a mostrar, enquanto o documento não muda.
    pub(super) fn refusal(self, revision: u64) -> Option<VertexRefusal> {
        let (at, refusal) = (*self.refused.read())?;
        (at == revision).then_some(refusal)
    }
}
