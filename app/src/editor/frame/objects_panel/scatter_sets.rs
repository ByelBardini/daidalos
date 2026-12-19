//! Os conjuntos da Dispersão no painel Objetos (telas `#conjuntos*`): o seletor,
//! as ações e os diálogos de nome e de apagar. O painel só mostra e avisa: quem
//! usa o store grava. Nome inválido ou repetido fica no diálogo, sem evento.

use dioxus::prelude::*;

use crate::components::{
    Dialog, FormMessage, FormMessageTone, PrimaryButton, SecondaryButton, TextField,
};
use crate::i18n::{MessageArg, Translator, use_translator};
use crate::services::{ScatterSet, ScatterSetName};

/// O que o painel mostra dos conjuntos salvos.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::ScatterSetsView;
///
/// assert!(ScatterSetsView::default().chosen.is_none());
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScatterSetsView {
    /// Os conjuntos salvos, na ordem da lista.
    pub names: Vec<ScatterSetName>,
    /// O escolhido; `None` é "Sem conjunto".
    pub chosen: Option<ScatterSetName>,
    /// Se o pincel já não é o do escolhido.
    pub changed: bool,
    /// O que deu errado no store.
    pub problem: Option<ScatterSetsProblem>,
}

/// Falha do store que o painel anuncia.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::ScatterSetsProblem;
///
/// assert_ne!(ScatterSetsProblem::Unreadable, ScatterSetsProblem::NotSaved);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScatterSetsProblem {
    /// O índice não pôde ser lido: sem seletor e sem ações.
    Unreadable,
    /// Uma gravação (salvar, renomear ou apagar) falhou.
    NotSaved,
}

/// O que o usuário pediu sobre os conjuntos.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::ScatterSetEvent;
///
/// assert_eq!(ScatterSetEvent::Pick(None), ScatterSetEvent::Pick(None));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum ScatterSetEvent {
    /// Escolheu na lista; `None` é "Sem conjunto".
    Pick(Option<ScatterSetName>),
    /// Salvar o pincel como um conjunto de nome ainda não usado.
    SaveNew(ScatterSetName),
    /// Gravar o pincel por cima do escolhido.
    SaveChanges,
    /// Trocar o nome de um conjunto.
    Rename {
        /// O nome atual.
        from: ScatterSetName,
        /// O novo, que nenhum outro usa.
        to: ScatterSetName,
    },
    /// Apagar, já confirmado.
    Remove(ScatterSetName),
}

const NAME_FIELD: &str = "scatter-set-name";
const FORM_ID: &str = "scatter-set-form";
const SELECT_ID: &str = "scatter-set";

/// O diálogo aberto pelas ações.
#[derive(Debug, Clone, PartialEq)]
enum SetDialog {
    Save,
    Rename(ScatterSetName),
    Remove(ScatterSetName),
}

/// O bloco "Conjunto" acima da busca; `marked` é quantos objetos estão marcados.
#[component]
pub(super) fn ScatterSetPicker(
    view: ScatterSetsView,
    marked: usize,
    on_event: EventHandler<ScatterSetEvent>,
) -> Element {
    let translator = use_translator();
    let mut dialog = use_signal(|| None::<SetDialog>);
    if view.problem == Some(ScatterSetsProblem::Unreadable) {
        let text = translator.tr("scatter-set-unreadable");
        return rsx! { FormMessage { tone: FormMessageTone::Error, text } };
    }
    rsx! {
        div { class: "scatter-set",
            if view.problem == Some(ScatterSetsProblem::NotSaved) {
                FormMessage { tone: FormMessageTone::Error, text: translator.tr("scatter-set-not-saved") }
            }
            if view.names.is_empty() {
                p { class: "objects-note", {translator.tr("scatter-set-empty")} }
            } else {
                SetSelect { names: view.names.clone(), chosen: view.chosen.clone(), on_event }
            }
            SetActions {
                chosen: view.chosen.clone(),
                changed: view.changed,
                marked,
                on_open: move |opened| dialog.set(Some(opened)),
                on_save_changes: move |()| on_event.call(ScatterSetEvent::SaveChanges),
            }
        }
        if let Some(opened) = dialog() {
            OpenDialog {
                opened,
                names: view.names,
                marked,
                on_close: move |()| dialog.set(None),
                on_done: move |event| {
                    dialog.set(None);
                    on_event.call(event);
                },
            }
        }
    }
}

#[component]
fn OpenDialog(
    opened: SetDialog,
    names: Vec<ScatterSetName>,
    marked: usize,
    on_close: EventHandler<()>,
    on_done: EventHandler<ScatterSetEvent>,
) -> Element {
    let body = match opened {
        SetDialog::Save => rsx! { NameDialog { names, marked, on_close, on_done } },
        SetDialog::Rename(from) => rsx! {
            NameDialog { names, marked, renaming: from, on_close, on_done }
        },
        SetDialog::Remove(name) => rsx! { RemoveDialog { name, on_close, on_done } },
    };
    rsx! {
        // As teclas digitadas no diálogo não são atalhos do editor.
        div { onkeydown: |event| event.stop_propagation(), {body} }
    }
}

#[component]
fn SetSelect(
    names: Vec<ScatterSetName>,
    chosen: Option<ScatterSetName>,
    on_event: EventHandler<ScatterSetEvent>,
) -> Element {
    let translator = use_translator();
    let current = chosen.as_ref().map_or("", ScatterSetName::as_str);
    let current = current.to_owned();
    let listed = names.clone();
    let pick = move |event: FormEvent| {
        let value = event.value();
        let picked = listed.iter().find(|name| name.as_str() == value).cloned();
        on_event.call(ScatterSetEvent::Pick(picked));
    };
    rsx! {
        label { class: "form-field__label", r#for: SELECT_ID, {translator.tr("scatter-set-label")} }
        // As setas e letras na lista não são atalhos do editor.
        div { class: "scatter-set__row", onkeydown: |event| event.stop_propagation(),
            select { id: SELECT_ID, value: "{current}", onchange: pick,
                option { value: "", selected: chosen.is_none(), {translator.tr("scatter-set-none")} }
                for name in names {
                    option {
                        key: "{name.as_str()}",
                        value: "{name.as_str()}",
                        selected: chosen.as_ref() == Some(&name),
                        "{name.as_str()}"
                    }
                }
            }
        }
    }
}

#[component]
fn SetActions(
    chosen: Option<ScatterSetName>,
    changed: bool,
    marked: usize,
    on_open: EventHandler<SetDialog>,
    on_save_changes: EventHandler<()>,
) -> Element {
    let translator = use_translator();
    let nothing = marked == 0;
    let save_label = translator.tr(if chosen.is_some() {
        "scatter-set-save-new"
    } else {
        "scatter-set-save"
    });
    rsx! {
        div { class: "scatter-set__actions",
            if chosen.is_some() && changed {
                Action {
                    action: "save-changes",
                    label: translator.tr("scatter-set-save-changes"),
                    disabled: nothing || marked > ScatterSet::MAX_OBJECTS,
                    on_click: move |()| on_save_changes.call(()),
                }
            }
            Action {
                action: "save-new",
                label: save_label,
                disabled: nothing,
                on_click: move |()| on_open.call(SetDialog::Save),
            }
            if let Some(name) = chosen {
                ChosenActions { name, on_open }
            }
        }
    }
}

#[component]
fn ChosenActions(name: ScatterSetName, on_open: EventHandler<SetDialog>) -> Element {
    let translator = use_translator();
    let renamed = name.clone();
    rsx! {
        Action {
            action: "rename",
            label: translator.tr("scatter-set-rename"),
            on_click: move |()| on_open.call(SetDialog::Rename(renamed.clone())),
        }
        Action {
            action: "remove",
            label: translator.tr("scatter-set-remove"),
            destructive: true,
            on_click: move |()| on_open.call(SetDialog::Remove(name.clone())),
        }
    }
}

/// Um botão de texto marcado por `data-action`.
#[component]
fn Action(
    action: &'static str,
    label: String,
    #[props(default)] disabled: bool,
    #[props(default)] destructive: bool,
    on_click: EventHandler<()>,
) -> Element {
    rsx! {
        button {
            class: if destructive { "text-button text-button--destructive" } else { "text-button" },
            r#type: "button",
            "data-action": action,
            disabled,
            onclick: move |_| on_click.call(()),
            "{label}"
        }
    }
}

/// Uma contagem como argumento de mensagem.
fn whole(count: usize) -> MessageArg {
    MessageArg::from(u32::try_from(count).unwrap_or(u32::MAX))
}

/// Para que o nome é pedido: salvar (sem `renaming`) ou renomear.
struct Naming {
    names: Vec<ScatterSetName>,
    renaming: Option<ScatterSetName>,
    marked: usize,
}

impl Naming {
    /// O nome digitado, ou o texto que fica no diálogo. Renomear para o mesmo
    /// nome com outra caixa vale.
    fn checked_name(&self, translator: &Translator, typed: &str) -> Result<ScatterSetName, String> {
        let name = ScatterSetName::new(typed).map_err(|error| {
            tracing::debug!(%error, "scatter set name refused");
            let max = whole(ScatterSetName::MAX_CHARS);
            translator.tr_with("scatter-set-error-name", &[("max", max)])
        })?;
        let folded = name.folded();
        let renaming = self.renaming.as_ref();
        let mut others = self.names.iter().filter(|other| Some(*other) != renaming);
        match others.find(|other| other.folded() == folded) {
            Some(other) => {
                let other = MessageArg::from(other.as_str().to_owned());
                Err(translator.tr_with("scatter-set-error-taken", &[("name", other)]))
            }
            None => Ok(name),
        }
    }

    /// O evento do diálogo; `None` quando nada mudou.
    fn accepted(
        &self,
        translator: &Translator,
        typed: &str,
    ) -> Result<Option<ScatterSetEvent>, String> {
        let to = self.checked_name(translator, typed)?;
        let Some(from) = self.renaming.clone() else {
            if self.marked > ScatterSet::MAX_OBJECTS {
                let max = whole(ScatterSet::MAX_OBJECTS);
                return Err(translator.tr_with("scatter-set-error-count", &[("max", max)]));
            }
            return Ok(Some(ScatterSetEvent::SaveNew(to)));
        };
        Ok((from != to).then_some(ScatterSetEvent::Rename { from, to }))
    }
}

/// Título, botão e descrição do diálogo de nome.
fn name_dialog_texts(
    translator: &Translator,
    renaming: bool,
    marked: usize,
) -> (String, String, Option<String>) {
    if renaming {
        let title = translator.tr("scatter-set-rename-title");
        return (title, translator.tr("scatter-set-rename-confirm"), None);
    }
    let title = translator.tr("scatter-set-save-title");
    let count = [("count", whole(marked))];
    let text = translator.tr_with("scatter-set-save-text", &count);
    (title.clone(), title, Some(text))
}

/// Salvar (sem `renaming`) ou renomear: o campo do nome.
#[component]
fn NameDialog(
    names: Vec<ScatterSetName>,
    marked: usize,
    #[props(default)] renaming: Option<ScatterSetName>,
    on_close: EventHandler<()>,
    on_done: EventHandler<ScatterSetEvent>,
) -> Element {
    let translator = use_translator();
    let initial = renaming.as_ref().map_or("", ScatterSetName::as_str);
    let initial = initial.to_owned();
    let typed = use_signal(move || initial);
    let mut error = use_signal(|| None::<String>);
    let (title, confirm, description) = name_dialog_texts(&translator, renaming.is_some(), marked);
    let naming = Naming {
        names,
        renaming,
        marked,
    };
    let submit = move |event: FormEvent| {
        event.prevent_default();
        match naming.accepted(&translator, &typed.peek()) {
            Ok(Some(done)) => on_done.call(done),
            Ok(None) => on_close.call(()),
            Err(text) => error.set(Some(text)),
        }
    };
    rsx! {
        Dialog { title_id: "scatter-set-title", title, description, on_close,
            form { id: "{FORM_ID}", onsubmit: submit,
                NameField { typed, error }
                DialogActions { confirm, on_close }
            }
        }
    }
}

#[component]
fn NameField(typed: Signal<String>, error: Signal<Option<String>>) -> Element {
    let translator = use_translator();
    let (mut typed, mut error) = (typed, error);
    rsx! {
        TextField {
            id: NAME_FIELD,
            label: translator.tr("scatter-set-name"),
            value: typed(),
            autocomplete: "off",
            error: error(),
            oninput: move |text| {
                typed.set(text);
                error.set(None);
            },
        }
    }
}

/// "Cancelar" e o botão que envia o formulário.
#[component]
fn DialogActions(
    confirm: String,
    #[props(default)] destructive: bool,
    on_close: EventHandler<()>,
) -> Element {
    let translator = use_translator();
    rsx! {
        div { class: "dialog__actions",
            SecondaryButton {
                label: translator.tr("scatter-set-cancel"),
                onclick: move |_| on_close.call(()),
            }
            PrimaryButton { label: confirm, inline: true, destructive }
        }
    }
}

#[component]
fn RemoveDialog(
    name: ScatterSetName,
    on_close: EventHandler<()>,
    on_done: EventHandler<ScatterSetEvent>,
) -> Element {
    let translator = use_translator();
    let shown = MessageArg::from(name.as_str().to_owned());
    let title = translator.tr_with("scatter-set-remove-title", &[("name", shown)]);
    let submit = move |event: FormEvent| {
        event.prevent_default();
        on_done.call(ScatterSetEvent::Remove(name.clone()));
    };
    rsx! {
        Dialog {
            title_id: "scatter-set-title",
            title,
            description: translator.tr("scatter-set-remove-text"),
            alert: true,
            on_close,
            form { id: "{FORM_ID}", onsubmit: submit,
                DialogActions {
                    confirm: translator.tr("scatter-set-remove"),
                    destructive: true,
                    on_close,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
