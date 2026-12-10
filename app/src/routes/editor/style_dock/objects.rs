//! A barra dos objetos selecionados: giro, escala, espelhos, ordem, duplicar e
//! apagar e, na segunda linha, a luz e o bloqueio.

use daidalos_core::document::PlacedObject;
use dioxus::prelude::*;

use crate::editor::frame::{ObjectBar, ObjectLightControls};
use crate::editor::map_editing::MapEditing;
use crate::editor::object_placing::Mirror;
use crate::editor::object_selection::{ObjectAction, ObjectLightEdit, ObjectLighting};
use crate::i18n::Translator;
use crate::services::IdSource;

use super::super::viewport_pane::{apply_object_action, apply_object_light};
use super::counted;

/// Os tratadores da barra dos objetos selecionados.
#[derive(Clone, Copy)]
pub(super) struct ObjectStyle {
    pub(super) action: Callback<ObjectAction, bool>,
    light: EventHandler<ObjectLightEdit>,
}

pub(super) fn use_object_style(
    editing: Signal<Option<MapEditing>>,
    ids: Option<std::sync::Arc<dyn IdSource>>,
) -> ObjectStyle {
    let action = use_callback(move |action: ObjectAction| {
        apply_object_action(editing, ids.as_deref(), action)
    });
    let light = use_callback(move |edit: ObjectLightEdit| apply_object_light(editing, edit));
    ObjectStyle { action, light }
}

/// Giro e escala do primeiro (ou "—" quando diferem) e o espelho ligado só
/// quando todos o têm.
pub(super) fn object_selection_bar(
    translator: &Translator,
    objects: &[PlacedObject],
    on: ObjectStyle,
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
    let lighting = ObjectLighting::of(objects);
    let on_action = on.action;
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
            second_row: rsx! { ObjectLightControls { lighting, on_change: on.light } },
        }
    })
}
