//! O `main` do viewport da tela do editor e os ouvintes dele (mouse, roda,
//! menu de contexto, resize), que alimentam o traço (`drawing`) e o gesto da
//! ferramenta Selecionar (com as teclas da seleção), a ferramenta Objeto, a
//! Dispersão e a pintura (Pincel, Célula e Borracha). No modo de marcar a área
//! de exportação, o botão esquerdo é só dele.

use std::cell::Cell;
use std::rc::Rc;

use daidalos_core::document::{LayerId, MapDocument};
use daidalos_core::geometry::WorldPoint;
use dioxus::html::input_data::MouseButton;
use dioxus::prelude::*;

use super::note_events::{NoteCardLayer, NoteLink};
use super::view_state::{MapLook, ViewState, pointer_at};
use crate::editor::camera::{Camera, ScreenPoint};
use crate::editor::map_editing::MapEditing;
use crate::editor::note_gesture::keeps_selection;
use crate::editor::paint_settings::{PaintTool, SizeStep};
use crate::editor::shape_drawing::{drawing_point, effective_snap};
use crate::editor::stress_scene::StressScene;
use crate::editor::tool::EditorTool;
use crate::editor::viewport::{Viewport, wheel_pixels};
use crate::i18n::use_translator;

mod area_gesture;
mod drawing;
mod export_area_gesture;
mod light_gesture;
mod light_selection;
mod note_gesture;
mod object_gesture;
mod opening_gesture;
mod paint_gesture;
mod scatter_gesture;
mod selection;
mod vertex_gesture;
mod wall_gesture;

pub(super) use area_gesture::AreaToolState;
use drawing::active_walls;
pub(super) use drawing::{DrawingState, Drawn, use_drawn_commit};
pub(super) use export_area_gesture::AreaMarking;
pub(super) use light_gesture::LightToolState;
pub(super) use light_selection::apply_lighting_action;
pub(super) use object_gesture::{
    ObjectToolState, apply_object_action, apply_object_light, apply_object_tint,
};
pub(super) use paint_gesture::PaintGestureState;
pub(super) use scatter_gesture::ScatterToolState;
pub(super) use selection::SelectionState;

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
    /// O ponto sob o cursor sem o snap do grid (a abertura encaixa ao longo
    /// do segmento, não no grid).
    fn raw_world(self) -> Option<WorldPoint> {
        Self {
            snap: false,
            ..self
        }
        .world()
    }

    fn world(self) -> Option<WorldPoint> {
        drawing_point(self.camera, self.at, self.snap)
            .inspect_err(|error| tracing::warn!(%error, "draw point outside the world"))
            .ok()
    }
}

/// O cursor das ferramentas que colocam: onde o item cairia e o ponto sem
/// snap, que diz o lado da parede.
#[derive(Debug, Clone, Copy, PartialEq)]
struct SnappedCursor {
    snapped: DraftPointer,
    raw: WorldPoint,
}

impl SnappedCursor {
    fn of(mouse: DrawPointer) -> Option<Self> {
        let snapped = DraftPointer {
            point: mouse.world()?,
            snapped: mouse.snap,
        };
        let raw = mouse.raw_world()?;
        Some(Self { snapped, raw })
    }

    /// `(onde cairia, o cursor sem snap)`.
    const fn spot(self) -> (WorldPoint, WorldPoint) {
        (self.snapped.point, self.raw)
    }

    /// A cruz do snap, só com snap efetivo.
    fn snap_cross(self) -> Option<WorldPoint> {
        self.snapped.snapped.then_some(self.snapped.point)
    }
}

/// As ferramentas com tamanho que podem agir agora.
#[derive(Clone, Copy)]
struct SizedTools {
    paints: Option<PaintTool>,
    painting: PaintGestureState,
    scatter: Option<ScatterToolState>,
    lamp: Option<LightToolState>,
    area: Option<AreaToolState>,
}

impl SizedTools {
    /// Aplica o passo à ferramenta ativa; `false` quando ela não tem tamanho.
    fn step(self, step: SizeStep) -> bool {
        if let Some(tool) = self.paints {
            self.painting.step(tool, step);
        } else if let Some(scatter) = self.scatter {
            scatter.step(step);
        } else if let Some(lamp) = self.lamp {
            lamp.step(step);
        } else if let Some(area) = self.area {
            area.step(step);
        } else {
            return false;
        }
        true
    }
}

/// Trocar de ferramenta ou de camada ativa (ou a camada passar a recusar
/// desenho) desiste do traço, da pintura e do gesto da seleção em curso; sair da
/// Selecionar ou a camada recusar limpa a seleção. A nota selecionada vale na
/// Selecionar e na Nota e cai em qualquer troca de ferramenta.
pub(super) fn use_cancel_gestures_on_change(
    (drawing, selecting, scatter, painting): (
        DrawingState,
        SelectionState,
        ScatterToolState,
        PaintGestureState,
    ),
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
    let previous = use_hook(|| Rc::new(Cell::new(*tool.peek())));
    let note_link = use_context::<NoteLink>();
    use_effect(move || {
        let (tool, (_, blocked)) = (tool(), target());
        let switched = previous.replace(tool) != tool;
        drawing.cancel();
        selecting.cancel();
        scatter.cancel();
        painting.cancel();
        // A lista seleciona a nota e troca a ferramenta no mesmo evento.
        let jumped = switched.then(|| note_link.take_jumped()).flatten();
        let selected = editing.peek().as_ref().and_then(|state| {
            let note = state.note_selection();
            let kept = note.is_some() && note == jumped;
            state.has_selection().then_some((note.is_some(), kept))
        });
        let Some((note, kept)) = selected else { return };
        if !blocked && keeps_selection(tool, switched && !kept, note) {
            return;
        }
        if let Some(state) = editing.write().as_mut() {
            state.clear_selection();
        }
    });
}

/// O `main` do viewport com os eventos de pan, zoom, cursor, traço e seleção.
/// Com a Mão, o botão esquerdo também arrasta; com uma forma ou a Parede e
/// `on_drawn` (há camada ativa que aceita o traço), o esquerdo traça, com snap
/// efetivo = `snap_on` XOR Alt, e o traço pronto vai a `on_drawn`. Com `selects` (a
/// Selecionar numa camada que aceita edição), o esquerdo seleciona, move e
/// redimensiona as formas da camada ativa de `editing`; com `notes` (a
/// ferramenta Nota), ele põe e arrasta os pinos. Desenha as camadas
/// de `document` (sem ele, só fundo e grid), a seleção e a prévia do traço.
/// Com `places` (a ferramenta Objeto numa camada que a aceita), o esquerdo
/// coloca o objeto de `objects`; na ferramenta Objeto, a roda com Shift ou Alt
/// muda o próximo objeto em vez do zoom. No Pincel, Célula, Borracha,
/// Dispersão, Luz e Área de luz (`sized_area`), Shift+roda muda o tamanho. Com `scatters` (a Dispersão), o
/// arraste esquerdo espalha os marcados de `scatter` e sair do viewport desiste.
/// Com `lights` (a ferramenta Luz), o clique esquerdo põe a luz de `lamp`.
/// Com `paints` (Pincel ou Célula numa camada de Chão, Borracha em qualquer
/// camada que aceite edição), o arraste esquerdo pinta ou apaga por
/// `painting`: soltar ou sair do viewport grava o traço.
/// Com `overlay`, o estado da leitura no lugar do mapa; `notice` (o aviso do
/// salvamento) fica no topo, por cima do mapa, e `style_bar` (a barra de
/// estilo) flutua centrada no topo, abaixo do aviso; `corner` (o minimapa) vai
/// no canto do mapa e some com o `overlay`.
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
    on_drawn: Option<EventHandler<Drawn>>,
    editing: Signal<Option<MapEditing>>,
    selecting: SelectionState,
    selects: bool,
    notes: bool,
    objects: ObjectToolState,
    places: bool,
    scatter: ScatterToolState,
    scatters: bool,
    lamp: LightToolState,
    lights: bool,
    painting: PaintGestureState,
    paints: Option<PaintTool>,
    sized_area: Option<AreaToolState>,
    #[props(default)] corner: Option<Element>,
) -> Element {
    let translator = use_translator();
    let mut pan = view.pan;
    let mut cursor = view.cursor;
    let hand_tool = tool == EditorTool::Hand;
    let opens = tool == EditorTool::OpeningTool;
    let draws = on_drawn.filter(|_| tool.is_shape() || tool == EditorTool::Wall || opens);
    let pan_state = (view.pan)();
    // O contexto vem do `use_export_link` da moldura.
    let marking = use_hook(try_consume_context::<AreaMarking>);
    let marked = marking.and_then(AreaMarking::draft);
    let note_link = use_hook(try_consume_context::<NoteLink>);
    let card_link = note_link
        .filter(|_| (selects || notes) && marked.is_none() && overlay.is_none())
        .filter(|_| !selecting.holds_a_pin());
    let hand_pans = hand_tool && marked.is_none();
    let pan_cursor = hand_pans || pan_state.is_dragging() || pan_state.is_space_held();
    let extra = match marked {
        Some(draft) => Some(AreaMarking::cursor_class(draft)),
        None => selecting.cursor_class().filter(|_| selects || notes),
    };
    let class = match extra.filter(|_| !pan_cursor) {
        Some(extra) => format!("{} {extra}", view.viewport_class(hand_pans)),
        None => view.viewport_class(hand_pans).to_owned(),
    };
    let (document, selection) = selecting.shown(editing, document);
    let document = painting.previewed(document, paints);
    let sized = SizedTools {
        paints,
        painting,
        scatter: scatters.then_some(scatter),
        lamp: lights.then_some(lamp),
        area: sized_area,
    };
    let dock = if notice.is_some() {
        "style-bar-dock style-bar-dock--below-notice"
    } else {
        "style-bar-dock"
    };
    let draft = if scatters {
        scatter.view()
    } else if places {
        objects.view()
    } else if lights {
        lamp.view()
    } else if let Some(tool) = paints {
        painting.view(tool)
    } else {
        drawing.view(&translator)
    };
    // No modo, só o retângulo em marcação: sem prévia, seleção nem barra delas.
    let (style_bar, draft, selection, pending) = match (marking, marked) {
        (Some(marking), Some(marked)) => (Some(marking.bar(marked.area())), None, None, None),
        _ => (style_bar, draft, selection, painting.pending(paints)),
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
                if pan.write().press_button(button, at, hand_pans) {
                    // O botão do meio abriria a rolagem automática do webview.
                    event.prevent_default();
                    return;
                }
                let snap = effective_snap(snap_on, event.modifiers().alt());
                let mouse = DrawPointer { camera: (view.camera)(), at, snap };
                let primary = button == MouseButton::Primary;
                if primary && note_link.is_some_and(NoteLink::holds_press) {
                    // O foco fica no campo do texto que não coube.
                    event.prevent_default();
                    return;
                }
                if marking.is_some_and(|marking| marking.press(primary, mouse)) {
                    return;
                }
                if selects && button == MouseButton::Primary {
                    selecting.press(editing, mouse, event.modifiers().shift());
                    return;
                }
                if notes && primary {
                    selecting.press_note_tool(editing, mouse);
                    return;
                }
                if places && button == MouseButton::Primary {
                    objects.press(mouse);
                    return;
                }
                if scatters && button == MouseButton::Primary {
                    scatter.press(mouse);
                    return;
                }
                if lights && button == MouseButton::Primary {
                    lamp.press(mouse);
                    return;
                }
                if let Some(tool) = paints.filter(|_| button == MouseButton::Primary) {
                    painting.press(tool, mouse);
                    return;
                }
                let Some(on_drawn) = draws.filter(|_| button == MouseButton::Primary) else {
                    return;
                };
                if opens {
                    drawing.aim(&active_walls(editing), mouse, true);
                } else if let Some(drawn) = drawing.press(tool, mouse) {
                    on_drawn.call(drawn);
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
                if marking.is_some_and(|marking| marking.track(mouse)) {
                    return;
                }
                if scatters {
                    scatter.track(mouse);
                } else if places {
                    objects.track(mouse);
                } else if lights {
                    lamp.track(mouse);
                } else if paints.is_some() {
                    painting.track(mouse, !pan.peek().is_dragging());
                } else if selects || notes {
                    selecting.track(editing, mouse, modifiers);
                } else if draws.is_some() && opens {
                    drawing.aim(&active_walls(editing), mouse, false);
                } else if draws.is_some() {
                    drawing.track(mouse, modifiers.shift());
                }
            },
            onmouseup: move |event| {
                let Some(button) = event.trigger_button() else { return };
                pan.write().release_button(button);
                if marking.is_some_and(AreaMarking::release) {
                    return;
                }
                if button == MouseButton::Primary {
                    painting.release(paints);
                }
                if (selects || notes) && button == MouseButton::Primary {
                    selecting.release(editing);
                    return;
                }
                if scatters && button == MouseButton::Primary {
                    scatter.release();
                    return;
                }
                let Some(on_drawn) = draws.filter(|_| button == MouseButton::Primary) else {
                    return;
                };
                if let Some(drawn) = drawing.release() {
                    on_drawn.call(drawn);
                }
            },
            ondoubleclick: move |event| {
                if marked.is_some() {
                    return;
                }
                if let Some(at) = pointer_at(&**event).filter(|_| selects) {
                    let mouse = DrawPointer { camera: (view.camera)(), at, snap: false };
                    selecting.double_click(editing, mouse);
                }
                let Some(on_drawn) = draws else { return };
                if let Some(drawn) = drawing.double_click() {
                    on_drawn.call(drawn);
                }
            },
            onmouseleave: move |_| {
                pan.write().cancel_drag();
                cursor.set(None);
                drawing.leave();
                selecting.cancel();
                objects.leave();
                scatter.leave();
                lamp.leave();
                painting.leave(paints);
                if let Some(marking) = marking {
                    marking.release();
                }
            },
            onwheel: move |event| {
                let (delta, modifiers) = (event.delta(), event.modifiers());
                let tools = marked.is_none();
                let turns_object = tools && tool == EditorTool::ObjectTool
                    && objects.wheel(delta, modifiers);
                let tool_wheel = turns_object
                    || SizeStep::from_wheel(delta, modifiers)
                        .is_some_and(|step| tools && sized.step(step));
                if tool_wheel {
                    // Shift+roda rolaria a página na horizontal.
                    event.prevent_default();
                    return;
                }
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
                    draft,
                    pending,
                    marking: marked,
                }
                {corner}
            }
            if let Some(link) = card_link {
                NoteCardLayer { link, view }
            }
        }
    }
}
