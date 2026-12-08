//! A barra de estilo sobre o viewport ligada à tela: a da seleção, que
//! repinta as selecionadas por comando, ou a da próxima forma, parede ou
//! abertura. Com objetos selecionados, a barra do objeto.

use std::sync::Arc;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{Opening, OpeningKind, PlacedObject};
use dioxus::prelude::*;

use crate::editor::frame::{
    ObjectBar, OpeningStyleBar, SelectedShapes, ShapeStyle, StyleBar, StyleEdit, WallStyle,
    WallStyleBar, WallStyleEdit,
};
use crate::editor::map_editing::MapEditing;
use crate::editor::object_placing::Mirror;
use crate::editor::object_selection::ObjectAction;
use crate::editor::opening_editing::{handled_opening, with_kind};
use crate::editor::tool::EditorTool;
use crate::editor::wall_selection::SelectedWalls;
use crate::i18n::{MessageArg, Translator};
use crate::services::IdSource;

use super::viewport_pane::apply_object_action;

/// O que está selecionado na camada ativa: formas, paredes, só aberturas ou
/// objetos.
pub(super) enum Selected {
    Shapes(SelectedShapes),
    Walls(SelectedWalls),
    Opening(Opening),
    Openings,
    Objects(Vec<PlacedObject>),
}

impl Selected {
    /// A seleção de `state`; sem seleção, `None`.
    pub(super) fn of(state: &MapEditing) -> Option<Self> {
        let chosen = state.object_selection();
        let objects: Vec<PlacedObject> = (state.active_objects().iter())
            .filter(|object| chosen.contains(&object.id))
            .cloned()
            .collect();
        if !objects.is_empty() {
            return Some(Self::Objects(objects));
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

    /// A chave Fluent da dica do rodapé.
    pub(super) const fn hint_key(&self) -> &'static str {
        match self {
            Self::Shapes(_) => "editor-selection-hint",
            Self::Walls(_) | Self::Openings => "editor-wall-selection-hint",
            Self::Opening(_) => "editor-opening-selection-hint",
            Self::Objects(_) => "editor-object-selection-hint",
        }
    }
}

/// As formas selecionadas da camada ativa e o estilo delas; sem seleção,
/// None.
fn selected_shapes(state: &MapEditing) -> Option<SelectedShapes> {
    let layer = state.document().layer(state.active_layer()?)?;
    SelectedShapes::of(layer.shapes(), state.selection())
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
    objects: Callback<ObjectAction, bool>,
}

impl SelectionStyle {
    /// X, Y e Ctrl+D sobre os objetos selecionados; devolve se a tecla foi
    /// usada.
    pub(super) fn object_key(self, key: &Key, modifiers: Modifiers) -> bool {
        ObjectAction::from_key(key, modifiers).is_some_and(|action| self.objects.call(action))
    }
}

/// A barra de estilo: a da seleção ("2 formas selecionadas"), se houver;
/// senão, a de `next` (a ferramenta desenha numa camada que a aceita): a da
/// próxima forma (sem título) ou a da próxima parede, guardada no sinal.
pub(super) fn style_bar(
    translator: &Translator,
    selected: Option<Selected>,
    on_selection: SelectionStyle,
    next: Option<NextStyle>,
) -> Option<Element> {
    match selected {
        Some(Selected::Shapes(shapes)) => {
            return Some(shape_selection_bar(translator, shapes, on_selection.shapes));
        }
        Some(Selected::Walls(walls)) => {
            return Some(wall_selection_bar(translator, walls, on_selection.walls));
        }
        Some(Selected::Opening(opening)) => {
            return Some(opening_selection_bar(
                translator,
                &opening,
                on_selection.opening,
            ));
        }
        Some(Selected::Openings) => return None,
        Some(Selected::Objects(objects)) => {
            return object_selection_bar(translator, &objects, on_selection.objects);
        }
        None => {}
    }
    Some(match next? {
        NextStyle::Shape(next_shape) => next_shape_bar(next_shape),
        NextStyle::Wall(next_wall) => next_wall_bar(translator, next_wall),
        NextStyle::Opening(next_kind) => next_opening_bar(translator, next_kind),
    })
}

fn counted(translator: &Translator, key: &str, count: usize) -> String {
    let count = u32::try_from(count).unwrap_or(u32::MAX);
    translator.tr_with(key, &[("count", MessageArg::from(count))])
}

fn shape_selection_bar(
    translator: &Translator,
    selection: SelectedShapes,
    on_change: EventHandler<StyleEdit>,
) -> Element {
    let title = counted(translator, "editor-selection-count", selection.ids.len());
    let (style, mixed) = (selection.style, selection.mixed);
    rsx! { StyleBar { title, style, mixed, on_change } }
}

fn wall_selection_bar(
    translator: &Translator,
    selection: SelectedWalls,
    on_change: EventHandler<WallStyleEdit>,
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

/// A barra dos objetos selecionados: giro e escala do primeiro (ou "—" quando
/// diferem) e o espelho ligado só quando todos o têm.
fn object_selection_bar(
    translator: &Translator,
    objects: &[PlacedObject],
    on_action: Callback<ObjectAction, bool>,
) -> Option<Element> {
    let first = objects.first()?;
    let title = counted(translator, "editor-object-selection-count", objects.len());
    let (rotation, scale) = (first.rotation, first.scale);
    let mixed = (
        objects.iter().any(|object| object.rotation != rotation),
        objects.iter().any(|object| object.scale != scale),
    );
    let flipped = (
        objects.iter().all(|object| object.flip_x),
        objects.iter().all(|object| object.flip_y),
    );
    Some(rsx! {
        ObjectBar {
            title,
            rotation,
            scale,
            flipped,
            mixed,
            on_mirror: move |axis: Mirror| {
                on_action.call(ObjectAction::Mirror(axis));
            },
            on_arrange: move |front| {
                let action = if front {
                    ObjectAction::BringToFront
                } else {
                    ObjectAction::SendToBack
                };
                on_action.call(action);
            },
            on_duplicate: move |()| {
                on_action.call(ObjectAction::Duplicate);
            },
            on_delete: move |()| {
                on_action.call(ObjectAction::Delete);
            },
        }
    })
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
    let objects = use_callback(move |action: ObjectAction| {
        apply_object_action(editing, ids.as_deref(), action)
    });
    SelectionStyle {
        shapes,
        walls,
        opening,
        objects,
    }
}
