//! Grupo ligado à tela: Ctrl+G, Ctrl+Shift+G e o botão Agrupar ou Desagrupar
//! que vai no fim das barras da seleção.

use std::sync::Arc;

use daidalos_core::commands::EditCommand;
use dioxus::prelude::*;

use crate::editor::grouping::{group_command, selected_group, ungroup_command};
use crate::editor::map_editing::MapEditing;
use crate::i18n::use_translator;
use crate::services::IdSource;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GroupAction {
    Group,
    Ungroup,
}

impl GroupAction {
    /// Ctrl+G ou Ctrl+Shift+G, sem Alt nem Meta.
    fn from_key(key: &Key, modifiers: Modifiers) -> Option<Self> {
        let Key::Character(text) = key else {
            return None;
        };
        let alone = !modifiers.intersects(Modifiers::ALT | Modifiers::META);
        if !alone || !modifiers.contains(Modifiers::CONTROL) || !text.eq_ignore_ascii_case("g") {
            return None;
        }
        let shift = modifiers.contains(Modifiers::SHIFT);
        Some(if shift { Self::Ungroup } else { Self::Group })
    }

    /// O `data-action` do botão e o fim da chave Fluent.
    const fn name(self) -> &'static str {
        match self {
            Self::Group => "group",
            Self::Ungroup => "ungroup",
        }
    }
}

/// O que as barras e o rodapé mostram do grupo da seleção.
#[derive(Clone, Default)]
pub(super) struct GroupControls {
    /// O botão do fim da barra.
    pub(super) button: Option<Element>,
    /// A seleção é exatamente um grupo inteiro.
    pub(super) whole: bool,
}

/// Quantas formas, paredes ou objetos estão selecionados.
fn chosen_count(state: &MapEditing) -> usize {
    let shapes = state.selection().len();
    let walls = state.wall_selection().walls.len();
    shapes.max(walls).max(state.object_selection().len())
}

/// O que o botão faz com a seleção: um grupo inteiro (ou um membro isolado) se
/// desagrupa, 2 ou mais se agrupam e um item solto não tem botão.
fn offered(state: &MapEditing) -> Option<GroupAction> {
    if selected_group(state).is_some() {
        return Some(GroupAction::Ungroup);
    }
    if chosen_count(state) >= 2 {
        return Some(GroupAction::Group);
    }
    ungroup_command(state).map(|_| GroupAction::Ungroup)
}

fn command_for(
    state: &MapEditing,
    ids: Option<&dyn IdSource>,
    action: GroupAction,
) -> Option<EditCommand> {
    match action {
        GroupAction::Group => group_command(state, ids?),
        GroupAction::Ungroup => ungroup_command(state),
    }
}

/// Os atalhos e o botão de grupo; `editable` é falso com o salvamento parado
/// ou a camada ativa recusando.
#[derive(Clone, Copy)]
pub(super) struct GroupKeys {
    editing: Signal<Option<MapEditing>>,
    editable: bool,
    apply: Callback<GroupAction, bool>,
}

pub(super) fn use_grouping(editing: Signal<Option<MapEditing>>, editable: bool) -> GroupKeys {
    let ids = use_hook(try_consume_context::<Arc<dyn IdSource>>);
    let apply = use_callback(move |action| execute(editing, ids.as_deref(), action));
    GroupKeys {
        editing,
        editable,
        apply,
    }
}

/// Executa a ação num passo de undo; devolve se havia o que mudar.
fn execute(
    mut editing: Signal<Option<MapEditing>>,
    ids: Option<&dyn IdSource>,
    action: GroupAction,
) -> bool {
    let mut guard = editing.write();
    let Some(state) = guard.as_mut() else {
        return false;
    };
    let Some(command) = command_for(state, ids, action) else {
        return false;
    };
    if let Err(error) = state.execute(command) {
        tracing::warn!(%error, ?action, "grouping refused");
    }
    true
}

impl GroupKeys {
    /// Atende o atalho; devolve se o editor ficou com a tecla. Com 2 ou mais
    /// itens ela nunca chega ao `WebView2`, que abriria a busca.
    pub(super) fn takes_key(&self, event: &KeyboardEvent) -> bool {
        let Some(action) = GroupAction::from_key(&event.key(), event.modifiers()) else {
            return false;
        };
        let several = self.editing.peek().as_ref().map(chosen_count) >= Some(2);
        let done = self.editable && self.apply.call(action);
        if several || done {
            event.prevent_default();
        }
        several || done
    }

    pub(super) fn controls(&self) -> GroupControls {
        let guard = self.editing.read();
        let Some(state) = guard.as_ref() else {
            return GroupControls::default();
        };
        let apply = self.apply;
        let button = offered(state).filter(|_| self.editable).map(|action| {
            let on_press = move |()| {
                apply.call(action);
            };
            rsx! { GroupButton { action, on_press } }
        });
        GroupControls {
            button,
            whole: selected_group(state).is_some(),
        }
    }
}

/// O divisor e o botão de texto, com o atalho na dica.
#[component]
fn GroupButton(action: GroupAction, on_press: EventHandler<()>) -> Element {
    let translator = use_translator();
    let name = action.name();
    rsx! {
        span { class: "style-bar__divider" }
        button {
            r#type: "button",
            class: "text-button",
            title: translator.tr(&format!("editor-{name}-title")),
            "data-action": name,
            onclick: move |_| on_press.call(()),
            {translator.tr(&format!("editor-{name}"))}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(text: &str, modifiers: Modifiers) -> Option<GroupAction> {
        GroupAction::from_key(&Key::Character(text.to_owned()), modifiers)
    }

    #[test]
    fn only_control_g_groups_and_shift_turns_it_into_ungroup() {
        let ctrl = Modifiers::CONTROL;
        assert_eq!(key("g", ctrl), Some(GroupAction::Group));
        assert_eq!(key("G", ctrl), Some(GroupAction::Group));
        assert_eq!(
            key("G", ctrl | Modifiers::SHIFT),
            Some(GroupAction::Ungroup)
        );
        assert_eq!(key("g", Modifiers::empty()), None);
        assert_eq!(key("g", ctrl | Modifiers::ALT), None);
        assert_eq!(key("g", ctrl | Modifiers::META), None);
        assert_eq!(key("h", ctrl), None);
    }
}
