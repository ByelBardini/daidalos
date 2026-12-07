//! O `main` do viewport da tela do editor e os ouvintes dele (mouse, roda,
//! menu de contexto, resize), o traço das formas em curso e o gesto da
//! ferramenta Selecionar (com as teclas da seleção).

use std::rc::Rc;
use std::sync::Arc;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{LayerId, MapDocument, ShapeId};
use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
use dioxus::html::input_data::MouseButton;
use dioxus::prelude::*;

use super::view_state::{MapLook, ViewState, pointer_at};
use crate::editor::camera::{Camera, ScreenPoint};
use crate::editor::frame::ShapeStyle;
use crate::editor::map_editing::MapEditing;
use crate::editor::polygon_drawing::{PolygonDraft, PolygonStep};
use crate::editor::shape_drawing::{DragShapeDraft, DragShapeKind, drawing_point, effective_snap};
use crate::editor::stress_scene::StressScene;
use crate::editor::tool::EditorTool;
use crate::editor::viewport::{DraftShape, DraftView, Viewport, wheel_pixels};
use crate::i18n::use_translator;
use crate::services::IdSource;

mod selection;

pub(super) use selection::{SelectionState, apply_selection_key};

/// Onde o próximo ponto cairia e se o snap valeu nele (a cruz do snap).
#[derive(Debug, Clone, Copy, PartialEq)]
struct DraftPointer {
    point: WorldPoint,
    snapped: bool,
}

/// Onde o mouse está para o traço: a câmera do momento, o pixel e se o snap
/// vale (o interruptor XOR Alt).
#[derive(Debug, Clone, Copy)]
struct DrawPointer {
    camera: Camera,
    at: ScreenPoint,
    snap: bool,
}

impl DrawPointer {
    fn world(self) -> Option<WorldPoint> {
        drawing_point(self.camera, self.at, self.snap)
            .inspect_err(|error| tracing::warn!(%error, "draw point outside the world"))
            .ok()
    }
}

/// O traço em curso: o arraste do retângulo/elipse, o polígono e o ponto sob
/// o cursor. Os sinais são `Copy`: os handlers levam a struct inteira.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct DrawingState {
    drag: Signal<Option<DragShapeDraft>>,
    polygon: Signal<PolygonDraft>,
    pointer: Signal<Option<DraftPointer>>,
}

const fn drag_kind(tool: EditorTool) -> Option<DragShapeKind> {
    match tool {
        EditorTool::Rectangle => Some(DragShapeKind::Rectangle),
        EditorTool::Ellipse => Some(DragShapeKind::Ellipse),
        EditorTool::Select | EditorTool::Hand | EditorTool::Polygon => None,
    }
}

/// A distância em pixels de tela de `at` ao primeiro ponto do polígono; sem
/// ponto (ou fora do mundo), infinita.
fn distance_to_first(camera: Camera, draft: &PolygonDraft, at: ScreenPoint) -> f32 {
    let first = draft
        .points()
        .first()
        .and_then(|first| camera.world_to_screen(*first).ok());
    first.map_or(f32::INFINITY, |first| {
        (first.x() - at.x()).hypot(first.y() - at.y())
    })
}

impl DrawingState {
    pub(super) fn use_new() -> Self {
        Self {
            drag: use_signal(|| None),
            polygon: use_signal(PolygonDraft::default),
            pointer: use_signal(|| None),
        }
    }

    /// Desiste de qualquer traço (trocou a ferramenta ou a camada).
    pub(super) fn cancel(mut self) {
        if self.drag.peek().is_some() {
            self.drag.set(None);
        }
        if self.polygon.peek().is_drawing() {
            self.polygon.write().escape();
        }
        if self.pointer.peek().is_some() {
            self.pointer.set(None);
        }
    }

    /// Enter, Backspace ou Esc com traço em curso; outra tecla → `None`.
    pub(super) fn key(mut self, key: &Key) -> Option<PolygonStep> {
        if *key == Key::Escape && self.drag.peek().is_some() {
            self.drag.set(None);
            return Some(PolygonStep::Continue);
        }
        if !self.polygon.peek().is_drawing() {
            return None;
        }
        self.polygon.write().key(key)
    }

    /// O botão esquerdo desceu em `at`: começa o arraste ou põe o ponto do
    /// polígono; o polígono fechado volta como forma.
    fn press(mut self, tool: EditorTool, mouse: DrawPointer) -> Option<ShapeGeometry> {
        let point = mouse.world()?;
        if let Some(kind) = drag_kind(tool) {
            self.drag.set(Some(DragShapeDraft::start(kind, point)));
            return None;
        }
        let distance = distance_to_first(mouse.camera, &self.polygon.peek(), mouse.at);
        match self.polygon.write().click(point, distance) {
            PolygonStep::Close(shape) => Some(shape),
            PolygonStep::Continue | PolygonStep::Invalid => None,
        }
    }

    /// O cursor foi a `mouse`: anota o ponto e estica o arraste (`square`,
    /// o Shift, = lado igual).
    fn track(mut self, mouse: DrawPointer, square: bool) {
        let Some(point) = mouse.world() else {
            self.pointer.set(None);
            return;
        };
        self.pointer.set(Some(DraftPointer {
            point,
            snapped: mouse.snap,
        }));
        if let Some(drag) = self.drag.write().as_mut() {
            drag.update(point, square);
        }
    }

    /// O botão esquerdo subiu: a forma do arraste, se tem área.
    fn release(mut self) -> Option<ShapeGeometry> {
        self.drag.take()?.finish()
    }

    fn double_click(mut self) -> Option<ShapeGeometry> {
        if !self.polygon.peek().is_drawing() {
            return None;
        }
        match self.polygon.write().double_click() {
            PolygonStep::Close(shape) => Some(shape),
            PolygonStep::Continue | PolygonStep::Invalid => None,
        }
    }

    /// O cursor saiu do viewport: o arraste e a cruz somem; o polígono fica.
    fn leave(mut self) {
        self.drag.set(None);
        self.pointer.set(None);
    }

    /// A prévia para o viewport; nada em traço e sem cruz → `None`.
    fn view(self) -> Option<DraftView> {
        let pointer = *self.pointer.read();
        let polygon = self.polygon.read();
        let shape = match *self.drag.read() {
            Some(drag) => drag.preview().map(DraftShape::Outline),
            None if polygon.is_drawing() => Some(DraftShape::Polygon {
                points: polygon.points().to_vec(),
                cursor: pointer.map(|pointer| pointer.point),
            }),
            None => None,
        };
        let snap_cross = pointer
            .filter(|pointer| pointer.snapped)
            .map(|pointer| pointer.point);
        (shape.is_some() || snap_cross.is_some()).then_some(DraftView { shape, snap_cross })
    }
}

/// Põe a forma traçada na camada ativa com o estilo `style` e o id `id`; a
/// recusa do core fica no log (o documento não muda).
fn add_drawn_shape(
    mut editing: Signal<Option<MapEditing>>,
    id: ShapeId,
    style: &ShapeStyle,
    geometry: ShapeGeometry,
) {
    let mut guard = editing.write();
    let Some(state) = guard.as_mut() else { return };
    let Some(layer) = state.active_layer() else {
        return;
    };
    let shape = style.area_fill(id, geometry);
    if let Err(error) = state.execute(EditCommand::AddShape { layer, shape }) {
        tracing::warn!(%error, "drawn shape refused");
    }
}

/// O destino da forma traçada: o id vem da [`IdSource`] do contexto (sem
/// ela, a forma não entra e fica no log) e o estilo, de `style`.
pub(super) fn use_shape_commit(
    editing: Signal<Option<MapEditing>>,
    style: Signal<ShapeStyle>,
) -> EventHandler<ShapeGeometry> {
    let ids = try_use_context::<Arc<dyn IdSource>>();
    use_callback(move |geometry: ShapeGeometry| {
        let Some(ids) = ids.as_deref() else {
            tracing::warn!("no IdSource in the context: the shape was not added");
            return;
        };
        add_drawn_shape(editing, ids.shape_id(), &style.read(), geometry);
    })
}

/// Trocar de ferramenta ou de camada ativa (ou a camada passar a recusar
/// desenho) desiste do traço e do gesto da seleção em curso; sair da
/// Selecionar ou a camada recusar limpa a seleção.
pub(super) fn use_cancel_gestures_on_change(
    gestures: (DrawingState, SelectionState),
    tool: Signal<EditorTool>,
    mut editing: Signal<Option<MapEditing>>,
) {
    let target = use_memo(move || {
        let guard = editing.read();
        let state = guard.as_ref();
        let layer: Option<LayerId> = state.and_then(MapEditing::active_layer);
        (
            layer,
            state.and_then(MapEditing::active_layer_block).is_some(),
        )
    });
    use_effect(move || {
        let (tool, (_, blocked)) = (tool(), target());
        gestures.0.cancel();
        gestures.1.cancel();
        let selected = editing
            .peek()
            .as_ref()
            .is_some_and(|state| !state.selection().is_empty());
        if !selected || (tool == EditorTool::Select && !blocked) {
            return;
        }
        if let Some(state) = editing.write().as_mut() {
            state.clear_selection();
        }
    });
}

/// O `main` do viewport com os eventos de pan, zoom, cursor, traço e seleção.
/// Com a Mão, o botão esquerdo também arrasta; com uma forma e `on_shape` (há
/// camada ativa que aceita desenho), o esquerdo traça, com snap efetivo =
/// `snap_on` XOR Alt, e a forma pronta vai a `on_shape`. Com `selects` (a
/// Selecionar numa camada que aceita edição), o esquerdo seleciona, move e
/// redimensiona as formas da camada ativa de `editing`. Desenha as camadas
/// de `document` (sem ele, só fundo e grid), a seleção e a prévia do traço.
/// Com `overlay`, o estado da leitura no lugar do mapa; `notice` (o aviso do
/// salvamento) fica no topo, por cima do mapa, e `style_bar` (a barra de
/// estilo) flutua centrada no topo, abaixo do aviso.
#[component]
pub(super) fn ViewportPane(
    view: ViewState,
    scene: Option<Rc<StressScene>>,
    document: Option<Rc<MapDocument>>,
    look: MapLook,
    overlay: Option<Element>,
    #[props(default)] notice: Option<Element>,
    #[props(default)] style_bar: Option<Element>,
    tool: EditorTool,
    drawing: DrawingState,
    snap_on: bool,
    on_shape: Option<EventHandler<ShapeGeometry>>,
    editing: Signal<Option<MapEditing>>,
    selecting: SelectionState,
    selects: bool,
) -> Element {
    let translator = use_translator();
    let mut pan = view.pan;
    let mut cursor = view.cursor;
    let hand_tool = tool == EditorTool::Hand;
    let draws = on_shape.filter(|_| tool.is_shape());
    let pan_state = (view.pan)();
    let pan_cursor = hand_tool || pan_state.is_dragging() || pan_state.is_space_held();
    let class = match selecting.cursor_class().filter(|_| selects && !pan_cursor) {
        Some(extra) => format!("{} {extra}", view.viewport_class(hand_tool)),
        None => view.viewport_class(hand_tool).to_owned(),
    };
    let (document, selection) = selecting.shown(editing, document);
    let dock = if notice.is_some() {
        "style-bar-dock style-bar-dock--below-notice"
    } else {
        "style-bar-dock"
    };
    rsx! {
        main {
            class,
            aria_label: translator.tr("editor-viewport"),
            onresize: move |event| {
                if let Ok(content) = event.get_content_box_size() {
                    view.resize(content.width, content.height);
                }
            },
            onmousedown: move |event| {
                let (Some(button), Some(at)) = (event.trigger_button(), pointer_at(&**event)) else {
                    return;
                };
                if pan.write().press_button(button, at, hand_tool) {
                    // O botão do meio abriria a rolagem automática do webview.
                    event.prevent_default();
                    return;
                }
                let snap = effective_snap(snap_on, event.modifiers().alt());
                let mouse = DrawPointer { camera: (view.camera)(), at, snap };
                if selects && button == MouseButton::Primary {
                    selecting.press(editing, mouse, event.modifiers().shift());
                    return;
                }
                let Some(on_shape) = draws.filter(|_| button == MouseButton::Primary) else {
                    return;
                };
                if let Some(shape) = drawing.press(tool, mouse) {
                    on_shape.call(shape);
                }
            },
            // O botão direito arrasta a vista: o menu do WebView2 não pode abrir.
            oncontextmenu: move |event| event.prevent_default(),
            onmousemove: move |event| {
                let Some(at) = pointer_at(&**event) else { return };
                view.track_cursor(at);
                let modifiers = event.modifiers();
                let snap = effective_snap(snap_on, modifiers.alt());
                let mouse = DrawPointer { camera: (view.camera)(), at, snap };
                if selects {
                    selecting.track(editing, mouse, modifiers.shift());
                } else if draws.is_some() {
                    drawing.track(mouse, modifiers.shift());
                }
            },
            onmouseup: move |event| {
                let Some(button) = event.trigger_button() else { return };
                pan.write().release_button(button);
                if selects && button == MouseButton::Primary {
                    selecting.release(editing);
                    return;
                }
                let Some(on_shape) = draws.filter(|_| button == MouseButton::Primary) else {
                    return;
                };
                if let Some(shape) = drawing.release() {
                    on_shape.call(shape);
                }
            },
            ondoubleclick: move |_| {
                let Some(on_shape) = draws.filter(|_| tool == EditorTool::Polygon) else {
                    return;
                };
                if let Some(shape) = drawing.double_click() {
                    on_shape.call(shape);
                }
            },
            onmouseleave: move |_| {
                pan.write().cancel_drag();
                cursor.set(None);
                drawing.leave();
                selecting.cancel();
            },
            onwheel: move |event| {
                if let Some(at) = pointer_at(&**event) {
                    view.zoom_wheel(at, wheel_pixels(event.delta()));
                }
            },
            {notice}
            if let Some(bar) = style_bar {
                div { class: dock, {bar} }
            }
            if let Some(overlay) = overlay {
                div { class: "editor-state", {overlay} }
            } else {
                Viewport {
                    camera: (view.camera)(),
                    size: (view.size)(),
                    grid: look.grid,
                    background: look.background,
                    scene,
                    document,
                    selection,
                    draft: drawing.view(),
                }
            }
        }
    }
}
