//! A Selecionar numa camada de Iluminação ligada à tela: o gesto em curso, a
//! prévia dele no documento desenhado, a caixa da seleção e duplicar/apagar.

use std::rc::Rc;

use daidalos_core::document::MapDocument;
use dioxus::prelude::*;

use super::DrawPointer;
use crate::editor::light_selection::{
    LightingAction, LightingChange, LightingGesture, LightingLayerSelection, LightingRelease,
};
use crate::editor::map_editing::MapEditing;
use crate::editor::selection_gesture::SelectionCursor;
use crate::editor::viewport::SelectionView;
use crate::services::IdSource;

fn layer_selection(state: &MapEditing) -> LightingLayerSelection<'_> {
    LightingLayerSelection {
        lights: state.active_lights(),
        areas: state.active_areas(),
        selected: state.lighting_selection(),
    }
}

/// Se a camada ativa tem luz ou área para a Selecionar pegar.
fn holds_lighting(state: &MapEditing) -> bool {
    !state.active_lights().is_empty() || !state.active_areas().is_empty()
}

/// Duplica ou apaga as luzes e áreas selecionadas num passo de undo; devolve
/// se havia o que fazer.
pub(in super::super) fn apply_lighting_action(
    mut editing: Signal<Option<MapEditing>>,
    ids: Option<&dyn IdSource>,
    action: LightingAction,
) -> bool {
    let mut guard = editing.write();
    let Some(state) = guard.as_mut() else {
        return false;
    };
    let Some(layer) = state.active_layer() else {
        return false;
    };
    let Some((command, pick)) = action.edit(layer, layer_selection(state), ids) else {
        return false;
    };
    match state.execute(command) {
        Ok(()) => state.select_lighting(pick),
        Err(error) => tracing::warn!(%error, ?action, "lighting action refused"),
    }
    true
}

/// O documento com as luzes e áreas como a prévia as deixa.
fn previewed(
    document: Rc<MapDocument>,
    state: &MapEditing,
    change: LightingChange,
) -> Rc<MapDocument> {
    let command = state.active_layer().and_then(|layer| change.command(layer));
    let Some(command) = command else {
        return document;
    };
    let mut copy = (*document).clone();
    match command.apply(&mut copy) {
        Ok(_) => Rc::new(copy),
        Err(error) => {
            tracing::warn!(%error, "lighting preview refused");
            document
        }
    }
}

/// A caixa das áreas (alças só sem luz junto), as luzes marcadas e o marquee.
fn selection_view(layer: LightingLayerSelection<'_>, gesture: LightingGesture) -> SelectionView {
    SelectionView {
        bounds: layer.area_bounds(),
        resizable: layer.selected.lights.is_empty(),
        lights: layer
            .chosen_lights()
            .map(|light| (light.position, light.source.radius.get()))
            .collect(),
        marquee: gesture.marquee(),
        ..SelectionView::default()
    }
}

/// O gesto em curso, a revisão em que começou e o cursor parado.
#[derive(Clone, Copy, PartialEq, Default)]
struct LightingHold {
    gesture: LightingGesture,
    revision: u64,
    hover: Option<SelectionCursor>,
}

impl LightingHold {
    /// O gesto, se o documento ainda é o de quando começou: desfazer no meio
    /// do arraste desiste dele.
    fn current(self, state: &MapEditing) -> LightingGesture {
        if self.revision == state.revision() {
            self.gesture
        } else {
            LightingGesture::default()
        }
    }
}

/// O gesto da Selecionar numa camada de Iluminação. Cada método devolve `false`
/// (ou `None`) quando a camada ativa não tem luz nem área.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct LightingPointer {
    hold: Signal<LightingHold>,
}

impl LightingPointer {
    pub(super) fn use_new() -> Self {
        Self {
            hold: use_signal(LightingHold::default),
        }
    }

    pub(super) fn cancel(mut self) {
        if *self.hold.peek() != LightingHold::default() {
            self.hold.set(LightingHold::default());
        }
    }

    pub(super) fn press(
        mut self,
        mut editing: Signal<Option<MapEditing>>,
        mouse: DrawPointer,
        shift: bool,
    ) -> bool {
        let pressed = editing.peek().as_ref().and_then(|state| {
            let point = mouse.camera.screen_to_world(mouse.at).ok()?;
            let spot = (mouse.at, point);
            let layer = layer_selection(state);
            let (gesture, pick) = LightingGesture::press(layer, mouse.camera, spot, shift);
            holds_lighting(state).then_some((gesture, pick, state.revision()))
        });
        let Some((gesture, pick, revision)) = pressed else {
            return false;
        };
        self.hold.set(LightingHold {
            gesture,
            revision,
            hover: None,
        });
        if let Some(pick) = pick
            && let Some(state) = editing.write().as_mut()
        {
            state.select_lighting(pick);
        }
        true
    }

    pub(super) fn track(
        self,
        editing: Signal<Option<MapEditing>>,
        mouse: DrawPointer,
        shift: bool,
    ) -> bool {
        let guard = editing.peek();
        let Some(state) = guard.as_ref().filter(|state| holds_lighting(state)) else {
            return false;
        };
        if self.hold.peek().current(state).is_idle() {
            self.point_at(layer_selection(state).hover_cursor(mouse.camera, mouse.at));
        } else {
            self.stretch(mouse, shift);
        }
        true
    }

    /// Guarda o cursor parado, sem redesenhar quando é o mesmo.
    fn point_at(mut self, cursor: Option<SelectionCursor>) {
        if self.hold.peek().hover != cursor {
            self.hold.write().hover = cursor;
        }
    }

    fn stretch(mut self, mouse: DrawPointer, shift: bool) {
        let Ok(point) = mouse.camera.screen_to_world(mouse.at) else {
            return;
        };
        if let Err(error) = self.hold.write().gesture.drag(point, mouse.snap, shift) {
            tracing::warn!(%error, "lighting drag outside the world");
        }
    }

    pub(super) fn release(mut self, mut editing: Signal<Option<MapEditing>>) -> bool {
        let hold = std::mem::take(&mut *self.hold.write());
        let outcome = editing.peek().as_ref().and_then(|state| {
            let layer = state.active_layer()?;
            hold.current(state).release(layer, layer_selection(state))
        });
        let ours = editing.peek().as_ref().is_some_and(holds_lighting);
        let mut guard = editing.write();
        let (Some(outcome), Some(state)) = (outcome, guard.as_mut()) else {
            return ours;
        };
        match outcome {
            LightingRelease::Select(pick) => state.select_lighting(pick),
            LightingRelease::Command(command) => {
                if let Err(error) = state.execute(command) {
                    tracing::warn!(%error, "lighting gesture refused");
                }
            }
        }
        true
    }

    pub(super) fn cursor_class(self) -> Option<&'static str> {
        let hold = *self.hold.read();
        let cursor = hold.gesture.cursor().or(hold.hover);
        cursor.map(SelectionCursor::class)
    }

    /// O documento com a prévia e a seleção no viewport; `None` quando a camada
    /// ativa não tem luz nem área.
    pub(super) fn shown(
        self,
        editing: Signal<Option<MapEditing>>,
        document: Option<Rc<MapDocument>>,
    ) -> Option<(Option<Rc<MapDocument>>, Option<SelectionView>)> {
        let hold = *self.hold.read();
        let guard = editing.read();
        let state = guard.as_ref().filter(|state| holds_lighting(state))?;
        let gesture = hold.current(state);
        let layer = layer_selection(state);
        let change = gesture.preview(layer);
        let document = match (document, change) {
            (Some(document), Some(change)) => Some(previewed(document, state, change)),
            (document, _) => document,
        };
        // A caixa segue a prévia: lê a camada do documento desenhado.
        let drawn = document.as_deref().zip(state.active_layer());
        let drawn = drawn.and_then(|(document, id)| document.layer(id));
        let layer = drawn.map_or(layer, |drawn| LightingLayerSelection {
            lights: drawn.lights(),
            areas: drawn.areas(),
            ..layer
        });
        let view = selection_view(layer, gesture);
        let visible = view.bounds.is_some() || !view.lights.is_empty() || view.marquee.is_some();
        Some((document, visible.then_some(view)))
    }
}
