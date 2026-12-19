//! A barra dos objetos selecionados: giro, escala, espelhos, ordem, duplicar e
//! apagar, a linha da tinta e a da luz e do bloqueio.

use daidalos_core::document::PlacedObject;
use dioxus::prelude::*;

use crate::editor::frame::{ObjectBar, ObjectLightControls, ObjectTintControls};
use crate::editor::map_editing::MapEditing;
use crate::editor::object_placing::Mirror;
use crate::editor::object_selection::{
    ObjectAction, ObjectLightEdit, ObjectLighting, ObjectTint, TintEdit,
};
use crate::i18n::Translator;
use crate::services::IdSource;

use super::super::group_events::GroupControls;
use super::super::viewport_pane::{apply_object_action, apply_object_light, apply_object_tint};
use super::counted;

/// Os tratadores da barra dos objetos selecionados.
#[derive(Clone, Copy)]
pub(super) struct ObjectStyle {
    pub(super) action: Callback<ObjectAction, bool>,
    restyle: EventHandler<ObjectRestyle>,
}

/// O que as linhas de baixo da barra mudam. Um tratador só: o conjunto das
/// barras passa por valor e tem limite de tamanho.
#[derive(Clone, Copy)]
enum ObjectRestyle {
    Light(ObjectLightEdit),
    Tint(TintEdit),
}

pub(super) fn use_object_style(
    editing: Signal<Option<MapEditing>>,
    ids: Option<std::sync::Arc<dyn IdSource>>,
) -> ObjectStyle {
    let action = use_callback(move |action: ObjectAction| {
        apply_object_action(editing, ids.as_deref(), action)
    });
    let restyle = use_callback(move |change: ObjectRestyle| match change {
        ObjectRestyle::Light(edit) => apply_object_light(editing, edit),
        ObjectRestyle::Tint(edit) => apply_object_tint(editing, edit),
    });
    ObjectStyle { action, restyle }
}

/// Giro e escala do primeiro (ou "—" quando diferem) e o espelho ligado só
/// quando todos o têm.
pub(super) fn object_selection_bar(
    translator: &Translator,
    objects: &[PlacedObject],
    on: ObjectStyle,
    group: GroupControls,
) -> Option<Element> {
    let first = objects.first()?;
    let count_key = if group.whole {
        "editor-object-group-count"
    } else {
        "editor-object-selection-count"
    };
    let title = counted(translator, count_key, objects.len());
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
    let tint = ObjectTint::of(objects);
    let (on_action, restyle) = (on.action, on.restyle);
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
            tint_row: rsx! {
                ObjectTintControls {
                    tint,
                    on_change: move |edit| restyle.call(ObjectRestyle::Tint(edit)),
                    group_button: group.button,
                }
            },
            second_row: rsx! {
                ObjectLightControls {
                    lighting,
                    on_change: move |edit| restyle.call(ObjectRestyle::Light(edit)),
                }
            },
        }
    })
}
