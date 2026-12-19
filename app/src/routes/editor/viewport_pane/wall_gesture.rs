//! A Selecionar numa camada de Paredes ligada ao viewport: o gesto em curso,
//! a prévia de mover e a caixa da seleção. Em camada de outro tipo, nada aqui
//! age e o gesto das formas segue.

use std::rc::Rc;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{LayerId, MapDocument, Wall};
use daidalos_core::geometry::WorldPoint;
use dioxus::prelude::*;

use super::DrawPointer;
use super::opening_gesture::OpeningPointer;
use super::vertex_gesture::VertexPointer;
use crate::editor::camera::ScreenPoint;
use crate::editor::map_editing::{LayerKind, MapEditing};
use crate::editor::opening_editing::{end_points, handled_opening};
use crate::editor::selection_gesture::SelectionCursor;
use crate::editor::vertex_editing::{VertexRefusal, handled_wall, midpoints};
use crate::editor::viewport::SelectionView;
use crate::editor::wall_selection::{
    WALL_REACH_PX, WallGesture, WallRelease, pick_at, remove_wall_selection, selection_bounds,
};

/// O apagar das paredes e aberturas selecionadas; sem elas, `None`.
pub(super) fn removal(state: &MapEditing, layer: LayerId) -> Option<EditCommand> {
    remove_wall_selection(layer, state.active_walls(), state.wall_selection())
}

/// A camada ativa, se é de Paredes.
fn walls_layer(state: &MapEditing) -> Option<LayerId> {
    let layer = state.document().layer(state.active_layer()?)?;
    (LayerKind::of(layer) == LayerKind::Walls).then(|| layer.id())
}

/// O ponto do mundo sob o mouse e a folga do clique em células.
pub(super) fn reach(mouse: DrawPointer) -> Option<(WorldPoint, f32)> {
    let point = mouse.camera.screen_to_world(mouse.at).ok()?;
    let edge = ScreenPoint::new(mouse.at.x() + WALL_REACH_PX, mouse.at.y()).ok()?;
    let edge = mouse.camera.screen_to_world(edge).ok()?;
    Some((point, edge.x() - point.x()))
}

fn apply(state: &mut MapEditing, outcome: WallRelease) {
    match outcome {
        WallRelease::Select(selection) => state.select_walls(selection),
        WallRelease::Command(command) => {
            if let Err(error) = state.execute(command) {
                tracing::warn!(%error, "wall move refused");
            }
        }
    }
}

/// O que o movimento do mouse deu numa camada de Paredes.
pub(super) enum WallTrack {
    /// A camada ativa não é de Paredes.
    NotWalls,
    /// O cursor a mostrar.
    Cursor(Option<SelectionCursor>),
}

/// O gesto das paredes em curso. O sinal é `Copy`.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct WallPointer {
    gesture: Signal<WallGesture>,
    vertex: VertexPointer,
    opening: OpeningPointer,
}

impl WallPointer {
    pub(super) fn use_new() -> Self {
        Self {
            gesture: use_signal(WallGesture::default),
            vertex: VertexPointer::use_new(),
            opening: OpeningPointer::use_new(),
        }
    }

    /// Desiste do gesto; o documento não muda.
    pub(super) fn cancel(mut self) {
        self.vertex.cancel();
        self.opening.cancel();
        if *self.gesture.peek() != WallGesture::Idle {
            self.gesture.set(WallGesture::Idle);
        }
    }

    /// O botão desceu; `false` se a camada ativa não é de Paredes.
    pub(super) fn press(
        mut self,
        mut editing: Signal<Option<MapEditing>>,
        mouse: DrawPointer,
        shift: bool,
    ) -> bool {
        let in_walls = editing.peek().as_ref().and_then(walls_layer).is_some();
        if in_walls && !shift && self.grab(editing, mouse) {
            return true;
        }
        let pressed = editing.peek().as_ref().and_then(|state| {
            walls_layer(state)?;
            let (walls, selected) = (state.active_walls(), state.wall_selection());
            Some(WallGesture::press(walls, selected, reach(mouse)?, shift))
        });
        let Some((gesture, selection)) = pressed else {
            return false;
        };
        self.gesture.set(gesture);
        if let (Some(selection), Some(state)) = (selection, editing.write().as_mut()) {
            state.select_walls(selection);
        }
        true
    }

    /// Um vértice ou uma abertura sob o cursor, que vencem o mover da parede.
    fn grab(self, editing: Signal<Option<MapEditing>>, mouse: DrawPointer) -> bool {
        if self.vertex.press(editing, mouse) {
            return true;
        }
        reach(mouse).is_some_and(|at| self.opening.press(editing, mouse, at))
    }

    /// O cursor andou: estica o gesto ou, parado, escolhe o cursor.
    pub(super) fn track(
        self,
        editing: Signal<Option<MapEditing>>,
        mouse: DrawPointer,
    ) -> WallTrack {
        let guard = editing.peek();
        let walls_state = guard.as_ref().filter(|state| walls_layer(state).is_some());
        let (Some(state), Some(at)) = (walls_state, reach(mouse)) else {
            return WallTrack::NotWalls;
        };
        if self.vertex.track(at.0, mouse.snap) || self.opening.track(at.0, mouse.snap) {
            return WallTrack::Cursor(Some(SelectionCursor::Move));
        }
        let gesture = *self.gesture.peek();
        let moving = match gesture {
            WallGesture::Idle => pick_at(state.active_walls(), at.0, at.1).is_some(),
            _ => self.stretch(at.0, mouse.snap),
        };
        WallTrack::Cursor(moving.then_some(SelectionCursor::Move))
    }

    /// Leva o gesto a `point`; diz se ele é o de mover.
    fn stretch(mut self, point: WorldPoint, snap: bool) -> bool {
        let dragged = self.gesture.write().drag(point, snap);
        if let Err(error) = dragged {
            tracing::warn!(%error, "wall drag outside the world");
        }
        matches!(*self.gesture.peek(), WallGesture::Moving { .. })
    }

    /// O botão subiu: mover ou a seleção da caixa; `false` sem gesto.
    pub(super) fn release(mut self, mut editing: Signal<Option<MapEditing>>) -> bool {
        if self.vertex.release(editing) || self.opening.release(editing) {
            return true;
        }
        let gesture = self.gesture.take();
        if gesture == WallGesture::Idle {
            return false;
        }
        let mut guard = editing.write();
        let Some(state) = guard.as_mut() else {
            return true;
        };
        let outcome = walls_layer(state)
            .and_then(|layer| gesture.release(layer, state.active_walls(), state.wall_selection()));
        if let Some(outcome) = outcome {
            apply(state, outcome);
        }
        true
    }

    /// O duplo clique divide o segmento da parede com alças.
    pub(super) fn double_click(self, editing: Signal<Option<MapEditing>>, mouse: DrawPointer) {
        let in_walls = editing.peek().as_ref().and_then(walls_layer).is_some();
        if let Some(at) = reach(mouse).filter(|_| in_walls) {
            self.vertex.split(editing, at);
        }
    }

    /// Esc no arraste de um ponto ou de uma abertura desiste só dele; `true`
    /// se havia.
    pub(super) fn escape(self) -> bool {
        self.vertex.cancel() || self.opening.cancel()
    }

    /// Del com um ponto clicado apaga o ponto; `false` sem ponto.
    pub(super) fn remove_vertex(self, state: &mut MapEditing) -> bool {
        self.vertex.remove(state)
    }

    pub(super) fn refusal(self, revision: u64) -> Option<VertexRefusal> {
        self.vertex.refusal(revision)
    }

    /// O documento (com a prévia de mover) e a caixa da seleção; `None` se a
    /// camada ativa não é de Paredes.
    pub(super) fn shown(
        self,
        editing: Signal<Option<MapEditing>>,
        document: Option<Rc<MapDocument>>,
    ) -> Option<(Option<Rc<MapDocument>>, Option<SelectionView>)> {
        let gesture = *self.gesture.read();
        let guard = editing.read();
        let state = guard.as_ref()?;
        let layer = walls_layer(state)?;
        let (walls, selected) = (state.active_walls(), state.wall_selection());
        let dragged = self.vertex.preview().map(|wall| vec![wall]);
        let preview = dragged
            .or_else(|| self.opening.preview())
            .or_else(|| gesture.preview(walls, selected));
        let now = merged(walls, preview.as_deref().unwrap_or_default());
        let handled = handled_wall(&now, selected);
        let ends = handled_opening(&now, selected);
        let bounds = selection_bounds(&now, selected);
        let view = SelectionView {
            bounds,
            marquee: gesture.marquee(),
            resizable: false,
            vertices: handled.map_or_else(Vec::new, |wall| wall.points().to_vec()),
            midpoints: handled.map_or_else(Vec::new, midpoints),
            picked: self.vertex.highlighted(state),
            ends: ends.map_or_else(Vec::new, |(wall, opening)| end_points(wall, opening)),
            ..SelectionView::default()
        };
        let visible = view.bounds.is_some() || view.marquee.is_some();
        let document = match (document, preview) {
            (Some(document), Some(walls)) => Some(previewed(document, layer, walls)),
            (document, _) => document,
        };
        Some((document, visible.then_some(view)))
    }
}

/// As paredes da camada com as da prévia no lugar das de mesmo id.
fn merged(walls: &[Wall], preview: &[Wall]) -> Vec<Wall> {
    let current = |wall: &Wall| {
        let changed = preview.iter().find(|changed| changed.id() == wall.id());
        changed.unwrap_or(wall).clone()
    };
    walls.iter().map(current).collect()
}

/// O documento com as paredes na posição da prévia; recusa → como está.
fn previewed(document: Rc<MapDocument>, layer: LayerId, walls: Vec<Wall>) -> Rc<MapDocument> {
    let mut copy = (*document).clone();
    match (EditCommand::ReplaceWalls { layer, walls }).apply(&mut copy) {
        Ok(_) => Rc::new(copy),
        Err(error) => {
            tracing::warn!(%error, "wall move preview refused");
            document
        }
    }
}
