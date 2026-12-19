//! A barra de estilo sobre o viewport ligada à tela: a da seleção, que
//! repinta as selecionadas por comando, ou a da próxima forma, parede ou
//! abertura. Com objetos selecionados, a barra do objeto; com luzes ou áreas,
//! a delas, com duplicar e apagar.

mod objects;

use std::sync::Arc;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{LightArea, Opening, OpeningKind, PlacedObject, PointLight};
use dioxus::prelude::*;

use crate::components::{Icon, IconName};
use crate::editor::area_drawing::AreaTint;
use crate::editor::frame::{
    AreaBar, LightBar, OpeningStyleBar, SelectedShapes, ShapeStyle, StyleBar, StyleEdit, WallStyle,
    WallStyleBar, WallStyleEdit,
};
use crate::editor::light_selection::{
    AreaEdit, AreaMix, LightEdit, LightMix, LightingAction, LightingLayerSelection, restyled_areas,
    restyled_lights,
};
use crate::editor::map_editing::MapEditing;
use crate::editor::object_selection::ObjectAction;
use crate::editor::opening_editing::{handled_opening, with_kind};
use crate::editor::tool::EditorTool;
use crate::editor::wall_selection::SelectedWalls;
use crate::i18n::{MessageArg, Translator, use_translator};
use crate::services::IdSource;

use self::objects::{ObjectStyle, object_selection_bar, use_object_style};
use super::group_events::GroupControls;
use super::viewport_pane::apply_lighting_action;

/// O que está selecionado na camada ativa: formas, paredes, só aberturas,
/// objetos, luzes e áreas ou uma nota.
pub(super) enum Selected {
    Note,
    Shapes(SelectedShapes),
    Walls(SelectedWalls),
    Opening(Opening),
    Openings,
    Objects(Vec<PlacedObject>),
    Lighting {
        lights: Vec<PointLight>,
        areas: Vec<LightArea>,
    },
}

impl Selected {
    /// A seleção de `state`; sem seleção, `None`.
    pub(super) fn of(state: &MapEditing) -> Option<Self> {
        if state.note_selection().is_some() {
            return Some(Self::Note);
        }
        let chosen = state.object_selection();
        let objects: Vec<PlacedObject> = (state.active_objects().iter())
            .filter(|object| chosen.contains(&object.id))
            .cloned()
            .collect();
        if !objects.is_empty() {
            return Some(Self::Objects(objects));
        }
        if let Some(lighting) = selected_lighting(state) {
            return Some(lighting);
        }
        if let Some(shapes) = selected_shapes(state) {
            return Some(Self::Shapes(shapes));
        }
        let chosen = state.wall_selection();
        if let Some(walls) = SelectedWalls::of(state.active_walls(), chosen) {
            return Some(Self::Walls(walls));
        }
        if let Some((_, opening)) = handled_opening(state.active_walls(), chosen) {
            return Some(Self::Opening(opening.clone()));
        }
        (!chosen.openings.is_empty()).then_some(Self::Openings)
    }

    /// A chave Fluent da dica do rodapé; `group` é a seleção ser um grupo.
    pub(super) const fn hint_key(&self, group: bool) -> &'static str {
        match self {
            Self::Shapes(_) | Self::Walls(_) | Self::Objects(_) if group => {
                "editor-group-selection-hint"
            }
            Self::Lighting { lights, .. } if lights.is_empty() => "editor-area-selection-hint",
            Self::Lighting { .. } => "editor-light-selection-hint",
            Self::Shapes(_) => "editor-selection-hint",
            Self::Walls(_) | Self::Openings => "editor-wall-selection-hint",
            Self::Opening(_) => "editor-opening-selection-hint",
            Self::Objects(_) => "editor-object-selection-hint",
            Self::Note => "editor-note-selection-hint",
        }
    }
}

/// As formas selecionadas da camada ativa e o estilo delas; sem seleção,
/// None.
fn selected_shapes(state: &MapEditing) -> Option<SelectedShapes> {
    let layer = state.document().layer(state.active_layer()?)?;
    SelectedShapes::of(layer.shapes(), state.selection())
}

/// A seleção de luzes e áreas da camada ativa, para ler ou mudar.
fn lighting_layer(state: &MapEditing) -> LightingLayerSelection<'_> {
    LightingLayerSelection {
        lights: state.active_lights(),
        areas: state.active_areas(),
        selected: state.lighting_selection(),
    }
}

fn selected_lighting(state: &MapEditing) -> Option<Selected> {
    let layer = lighting_layer(state);
    let lights: Vec<PointLight> = layer.chosen_lights().copied().collect();
    let areas: Vec<LightArea> = layer.chosen_areas().cloned().collect();
    let any = !lights.is_empty() || !areas.is_empty();
    any.then_some(Selected::Lighting { lights, areas })
}

/// O estilo da próxima coisa que a ferramenta ativa desenha.
#[derive(Clone, Copy)]
pub(super) enum NextStyle {
    Shape(Signal<ShapeStyle>),
    Wall(Signal<WallStyle>),
    Opening(Signal<OpeningKind>),
}

impl NextStyle {
    /// O da ferramenta `tool`; as que não desenham não têm.
    pub(super) fn of(
        tool: EditorTool,
        shape: Signal<ShapeStyle>,
        wall: Signal<WallStyle>,
        opening: Signal<OpeningKind>,
    ) -> Option<Self> {
        match tool {
            EditorTool::Wall => Some(Self::Wall(wall)),
            EditorTool::OpeningTool => Some(Self::Opening(opening)),
            _ => tool.is_shape().then_some(Self::Shape(shape)),
        }
    }
}

/// Os tratadores da barra de estilo da seleção.
#[derive(Clone, Copy)]
pub(super) struct SelectionStyle {
    shapes: EventHandler<StyleEdit>,
    walls: EventHandler<WallStyleEdit>,
    opening: EventHandler<OpeningKind>,
    objects: ObjectStyle,
    lighting: LightingStyle,
}

/// Os tratadores das barras da luz e da área sobre a seleção.
#[derive(Clone, Copy)]
struct LightingStyle {
    lights: EventHandler<LightEdit>,
    areas: EventHandler<AreaEdit>,
    action: EventHandler<LightingAction>,
}

impl SelectionStyle {
    /// X, Y, [, ] e Ctrl+D sobre os objetos selecionados e Ctrl+D sobre as
    /// luzes e áreas; devolve se a tecla foi usada.
    pub(super) fn selection_key(self, key: &Key, modifiers: Modifiers) -> bool {
        let objects = ObjectAction::from_key(key, modifiers)
            .is_some_and(|action| self.objects.action.call(action));
        if objects {
            return true;
        }
        let Some(action) = LightingAction::from_key(key, modifiers) else {
            return false;
        };
        self.lighting.action.call(action);
        true
    }
}

/// A barra de estilo: a da seleção ("2 formas selecionadas"), se houver;
/// senão, a de `next` (a ferramenta desenha numa camada que a aceita): a da
/// próxima forma (sem título) ou a da próxima parede, guardada no sinal. Com a
/// seleção vai o botão de grupo dela.
pub(super) fn style_bar(
    translator: &Translator,
    selected: Option<(Selected, GroupControls)>,
    on_selection: SelectionStyle,
    next: Option<NextStyle>,
) -> Option<Element> {
    if let Some((shown, group)) = selected {
        return selection_bar(translator, shown, on_selection, group);
    }
    Some(match next? {
        NextStyle::Shape(next_shape) => next_shape_bar(next_shape),
        NextStyle::Wall(next_wall) => next_wall_bar(translator, next_wall),
        NextStyle::Opening(next_kind) => next_opening_bar(translator, next_kind),
    })
}

fn selection_bar(
    translator: &Translator,
    selected: Selected,
    on: SelectionStyle,
    group: GroupControls,
) -> Option<Element> {
    match selected {
        Selected::Shapes(shapes) => Some(shape_selection_bar(translator, shapes, on.shapes, group)),
        Selected::Walls(walls) => Some(wall_selection_bar(translator, walls, on.walls, group)),
        Selected::Opening(opening) => Some(opening_selection_bar(translator, &opening, on.opening)),
        Selected::Openings | Selected::Note => None,
        Selected::Objects(objects) => object_selection_bar(translator, &objects, on.objects, group),
        Selected::Lighting { lights, areas } => {
            lighting_bar(translator, &lights, &areas, on.lighting)
        }
    }
}

fn counted(translator: &Translator, key: &str, count: usize) -> String {
    let count = u32::try_from(count).unwrap_or(u32::MAX);
    translator.tr_with(key, &[("count", MessageArg::from(count))])
}

fn shape_selection_bar(
    translator: &Translator,
    selection: SelectedShapes,
    on_change: EventHandler<StyleEdit>,
    group: GroupControls,
) -> Element {
    let title = counted(translator, "editor-selection-count", selection.ids.len());
    let (style, mixed) = (selection.style, selection.mixed);
    rsx! { StyleBar { title, style, mixed, on_change, group_button: group.button } }
}

fn wall_selection_bar(
    translator: &Translator,
    selection: SelectedWalls,
    on_change: EventHandler<WallStyleEdit>,
    group: GroupControls,
) -> Element {
    let title = counted(
        translator,
        "editor-wall-selection-count",
        selection.walls.len(),
    );
    rsx! {
        WallStyleBar {
            title,
            style: selection.style,
            mixed_thickness: selection.mixed_thickness,
            mixed_paint: selection.mixed_paint,
            on_change,
            group_button: group.button,
        }
    }
}

fn opening_selection_bar(
    translator: &Translator,
    opening: &Opening,
    on_change: EventHandler<OpeningKind>,
) -> Element {
    let title = counted(translator, "editor-opening-selection-count", 1);
    rsx! { OpeningStyleBar { title, kind: opening.kind, on_change } }
}

/// A barra da seleção da Iluminação: a da luz, a da área ou, com os dois,
/// só o título e as ações.
fn lighting_bar(
    translator: &Translator,
    lights: &[PointLight],
    areas: &[LightArea],
    on: LightingStyle,
) -> Option<Element> {
    let actions = rsx! { LightingActions { on_action: on.action } };
    if areas.is_empty() {
        let source = lights.first()?.source;
        let title = counted(translator, "editor-light-selection-count", lights.len());
        let mixed = LightMix::of(lights);
        return Some(rsx! {
            LightBar { title, source, mixed, on_change: on.lights, {actions} }
        });
    }
    if lights.is_empty() {
        let tint = AreaTint::from(areas.first()?.effect);
        let title = counted(translator, "editor-area-selection-count", areas.len());
        let mixed = AreaMix::of(areas);
        return Some(rsx! {
            AreaBar { title, tint, mixed, on_change: on.areas, {actions} }
        });
    }
    let count = lights.len() + areas.len();
    let title = counted(translator, "editor-lighting-selection-count", count);
    Some(rsx! {
        div {
            class: "style-bar",
            role: "toolbar",
            aria_label: title.clone(),
            onmousedown: move |event| event.stop_propagation(),
            onmousemove: move |event| event.stop_propagation(),
            ondoubleclick: move |event| event.stop_propagation(),
            onwheel: move |event| event.stop_propagation(),
            span { class: "style-bar__title", "{title}" }
            {actions}
        }
    })
}

/// Duplicar e apagar, no fim das barras da seleção.
#[component]
fn LightingActions(on_action: EventHandler<LightingAction>) -> Element {
    let translator = use_translator();
    let buttons = [
        (LightingAction::Duplicate, "duplicate", IconName::Copy),
        (LightingAction::Delete, "delete", IconName::Trash),
    ];
    rsx! {
        span { class: "style-bar__divider" }
        for (action, name, icon) in buttons {
            button {
                key: "{name}",
                r#type: "button",
                class: "icon-button icon-button--small object-bar__action",
                title: translator.tr(&format!("object-bar-{name}")),
                aria_label: translator.tr(&format!("object-bar-{name}")),
                "data-action": name,
                onclick: move |_| on_action.call(action),
                Icon { name: icon }
            }
        }
    }
}

/// Troca o tipo da abertura selecionada num passo de undo.
fn swap_kind(state: &mut MapEditing, kind: OpeningKind) {
    let chosen = handled_opening(state.active_walls(), state.wall_selection());
    let wall = chosen.and_then(|(_, opening)| with_kind(state.active_walls(), opening.id, kind));
    let (Some(layer), Some(wall)) = (state.active_layer(), wall) else {
        return;
    };
    let walls = vec![wall];
    if let Err(error) = state.execute(EditCommand::ReplaceWalls { layer, walls }) {
        tracing::warn!(%error, "opening kind refused");
    }
}

fn next_shape_bar(mut next_shape: Signal<ShapeStyle>) -> Element {
    rsx! {
        StyleBar {
            style: next_shape(),
            on_change: move |edit| {
                let next = next_shape().edited(edit);
                next_shape.set(next);
            },
        }
    }
}

fn next_opening_bar(translator: &Translator, mut next_kind: Signal<OpeningKind>) -> Element {
    let title = translator.tr("editor-opening-next");
    rsx! {
        OpeningStyleBar { title, kind: next_kind(), on_change: move |kind| next_kind.set(kind) }
    }
}

fn next_wall_bar(translator: &Translator, mut next_wall: Signal<WallStyle>) -> Element {
    let title = translator.tr("editor-wall-next");
    rsx! {
        WallStyleBar {
            title,
            style: next_wall(),
            on_change: move |edit| {
                let next = next_wall().edited(edit);
                next_wall.set(next);
            },
        }
    }
}

/// A barra de estilo da seleção: cada mudança vira um comando nas
/// selecionadas (um passo de undo); a recusa do core fica no log.
pub(super) fn use_selection_style(mut editing: Signal<Option<MapEditing>>) -> SelectionStyle {
    let shapes = use_callback(move |edit: StyleEdit| {
        let mut guard = editing.write();
        let Some(state) = guard.as_mut() else { return };
        let (Some(layer), Some(shown)) = (state.active_layer(), selected_shapes(state)) else {
            return;
        };
        if let Err(error) = state.execute(edit.command(shown.style, layer, shown.ids)) {
            tracing::warn!(%error, "selection style refused");
        }
    });
    let walls = use_callback(move |edit: WallStyleEdit| {
        let mut guard = editing.write();
        let Some(state) = guard.as_mut() else { return };
        let shown = SelectedWalls::of(state.active_walls(), state.wall_selection());
        let command = state
            .active_layer()
            .and_then(|layer| shown?.restyle(layer, &edit));
        if let Some(Err(error)) = command.map(|command| state.execute(command)) {
            tracing::warn!(%error, "wall selection style refused");
        }
    });
    let opening = use_callback(move |kind: OpeningKind| {
        if let Some(state) = editing.write().as_mut() {
            swap_kind(state, kind);
        }
    });
    let ids = use_hook(try_consume_context::<Arc<dyn IdSource>>);
    let lighting = use_lighting_style(editing, ids.clone());
    let objects = use_object_style(editing, ids);
    SelectionStyle {
        shapes,
        walls,
        opening,
        objects,
        lighting,
    }
}

/// Executa o comando que `build` monta sobre a seleção da Iluminação; sem
/// mudança, nenhum passo.
fn restyle(
    mut editing: Signal<Option<MapEditing>>,
    build: impl FnOnce(&MapEditing) -> Option<EditCommand>,
) {
    let mut guard = editing.write();
    let Some(state) = guard.as_mut() else { return };
    let Some(command) = build(state) else { return };
    if let Err(error) = state.execute(command) {
        tracing::warn!(%error, "lighting selection style refused");
    }
}

fn use_lighting_style(
    editing: Signal<Option<MapEditing>>,
    ids: Option<Arc<dyn IdSource>>,
) -> LightingStyle {
    let lights = use_callback(move |edit: LightEdit| {
        restyle(editing, |state| {
            restyled_lights(state.active_layer()?, lighting_layer(state), edit)
        });
    });
    let areas = use_callback(move |edit: AreaEdit| {
        restyle(editing, |state| {
            restyled_areas(state.active_layer()?, lighting_layer(state), edit)
        });
    });
    let action = use_callback(move |action: LightingAction| {
        apply_lighting_action(editing, ids.as_deref(), action);
    });
    LightingStyle {
        lights,
        areas,
        action,
    }
}
