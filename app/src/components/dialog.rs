//! Diálogo modal sobre o fundo escurecido. Esc fecha; o clique no fundo não,
//! para não perder o que foi digitado.

use dioxus::prelude::*;

const fn dialog_role(alert: bool) -> &'static str {
    if alert { "alertdialog" } else { "dialog" }
}

/// O script que põe o foco ao abrir: no `alert`, o botão secundário das ações
/// (o "Cancelar", para que Enter não apague nada); senão, o primeiro campo,
/// com o texto selecionado. Sem alvo, o próprio diálogo.
fn dialog_focus_script(title_id: &str, alert: bool) -> String {
    let target = if alert {
        ".dialog__actions .secondary-button"
    } else {
        "input, textarea, select"
    };
    format!(
        "const dialog = document.querySelector('[aria-labelledby=\"{title_id}\"]');\
         const target = dialog?.querySelector('{target}');\
         if (target) {{ target.focus(); target.select?.(); }} else {{ dialog?.focus(); }}"
    )
}

/// Diálogo modal (`div.dialog-backdrop` > `div.dialog`): título ligado por
/// `aria-labelledby`, descrição opcional por `aria-describedby`. `alert` vira
/// `alertdialog`, para a confirmação do que não tem volta. Os filhos vêm depois
/// do texto: campos e `div.dialog__actions`.
///
/// # Examples
///
/// ```
/// use daidalos_app::components::Dialog;
/// use dioxus::prelude::*;
///
/// fn empty_trash() -> Element {
///     rsx! {
///         Dialog {
///             title_id: "empty-trash-title",
///             title: "Esvaziar a lixeira?",
///             alert: true,
///             on_close: |()| {},
///         }
///     }
/// }
/// # let mut dom = VirtualDom::new(empty_trash);
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("role=\"alertdialog\""));
/// ```
#[component]
pub fn Dialog(
    #[props(into)] title_id: String,
    #[props(into)] title: String,
    #[props(default, into)] description: Option<String>,
    #[props(default)] alert: bool,
    on_close: EventHandler<()>,
    children: Element,
) -> Element {
    let focus_script = dialog_focus_script(&title_id, alert);
    use_effect(move || {
        document::eval(&focus_script);
    });
    let description_id = description.as_ref().map(|_| format!("{title_id}-text"));
    let described_by = description_id.clone();
    rsx! {
        div { class: "dialog-backdrop",
            div {
                class: "dialog",
                role: dialog_role(alert),
                tabindex: "-1",
                "aria-modal": "true",
                "aria-labelledby": "{title_id}",
                "aria-describedby": described_by,
                onkeydown: move |event| {
                    if event.key() == Key::Escape {
                        event.stop_propagation();
                        on_close.call(());
                    }
                },
                h2 { class: "dialog__title", id: "{title_id}", "{title}" }
                if let (Some(text), Some(id)) = (description, description_id) {
                    p { class: "dialog__text", id, "{text}" }
                }
                {children}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::*;
    use crate::components::key_events::{listeners_of, press_key};

    #[derive(Clone, Default)]
    struct CloseRecorder {
        calls: Rc<Cell<u32>>,
    }

    impl PartialEq for CloseRecorder {
        fn eq(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.calls, &other.calls)
        }
    }

    #[component]
    fn EmptyTrashDialog(recorder: CloseRecorder, alert: bool) -> Element {
        let calls = recorder.calls;
        rsx! {
            Dialog {
                title_id: "empty-title",
                title: "Esvaziar a lixeira?",
                description: "11 mapas e 2 pastas serão apagados de vez.",
                alert,
                on_close: move |()| calls.set(calls.get() + 1),
                div { class: "dialog__actions", "ações" }
            }
        }
    }

    fn dialog_dom(recorder: &CloseRecorder, alert: bool) -> VirtualDom {
        let props = EmptyTrashDialogProps {
            recorder: recorder.clone(),
            alert,
        };
        VirtualDom::new_with_props(EmptyTrashDialog, props)
    }

    fn render(alert: bool) -> String {
        let mut dom = dialog_dom(&CloseRecorder::default(), alert);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn alert_dialog_is_modal_and_labelled_by_its_title() {
        let html = render(true);
        assert!(html.contains("role=\"alertdialog\""), "{html}");
        assert!(html.contains("aria-modal=\"true\""), "{html}");
        assert!(html.contains("aria-labelledby=\"empty-title\""), "{html}");
        assert!(
            html.contains("<h2 class=\"dialog__title\" id=\"empty-title\">"),
            "{html}"
        );
    }

    #[test]
    fn description_is_linked_and_children_come_after_it() {
        let html = render(false);
        assert!(html.contains("role=\"dialog\""), "{html}");
        assert!(
            html.contains("aria-describedby=\"empty-title-text\""),
            "{html}"
        );
        let text = html
            .find("id=\"empty-title-text\"")
            .expect("the description is drawn");
        let actions = html.find("dialog__actions").expect("the children render");
        assert!(text < actions, "{html}");
    }

    #[test]
    fn escape_closes_once_and_other_keys_do_not() {
        let recorder = CloseRecorder::default();
        let mut dom = dialog_dom(&recorder, true);
        let keydown = listeners_of(&mut dom, "keydown");
        assert_eq!(keydown.len(), 1, "only the dialog listens to keys");
        press_key(&dom, keydown[0], Key::Enter);
        assert_eq!(recorder.calls.get(), 0);
        press_key(&dom, keydown[0], Key::Escape);
        assert_eq!(recorder.calls.get(), 1);
    }

    #[test]
    fn backdrop_has_no_click_that_closes() {
        let mut dom = dialog_dom(&CloseRecorder::default(), false);
        assert_eq!(
            listeners_of(&mut dom, "click").len(),
            0,
            "no click listener"
        );
    }

    #[test]
    fn focus_goes_to_cancel_in_alerts_and_to_the_first_field_otherwise() {
        let alert = dialog_focus_script("empty-title", true);
        assert!(
            alert.contains("[aria-labelledby=\"empty-title\"]"),
            "{alert}"
        );
        assert!(
            alert.contains(".dialog__actions .secondary-button"),
            "{alert}"
        );
        let form = dialog_focus_script("new-map-title", false);
        assert!(form.contains("input, textarea, select"), "{form}");
    }
}
