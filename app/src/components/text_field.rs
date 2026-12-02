//! Campo de texto com rótulo acima, ligado por `for`, e o erro em linha ligado
//! por `aria-describedby`. A parte do `input` e do erro é compartilhada com o
//! campo de senha (`password_field.rs`).

use dioxus::prelude::*;

/// O id do parágrafo de erro de um campo: `"<id>-error"`.
pub(super) fn field_error_id(field_id: &str) -> String {
    format!("{field_id}-error")
}

/// O `input.text-input` dos campos: com erro, `aria-invalid` e o
/// `aria-describedby` apontando para o parágrafo do erro.
#[component]
pub(super) fn TextInput(
    id: String,
    value: String,
    input_type: &'static str,
    autocomplete: String,
    placeholder: Option<String>,
    has_error: bool,
    oninput: EventHandler<String>,
) -> Element {
    rsx! {
        input {
            class: "text-input",
            id: id.clone(),
            r#type: input_type,
            autocomplete,
            placeholder,
            value,
            aria_invalid: has_error.then_some("true"),
            aria_describedby: has_error.then(|| field_error_id(&id)),
            oninput: move |event: FormEvent| oninput.call(event.value()),
        }
    }
}

/// O texto do erro sob o campo, com o id que o `aria-describedby` aponta.
#[component]
pub(super) fn FieldError(field_id: String, text: Option<String>) -> Element {
    let Some(text) = text else {
        return rsx! {};
    };
    rsx! {
        p { class: "form-field__error", id: field_error_id(&field_id), "{text}" }
    }
}

/// Campo de texto de formulário (`div.form-field`). O texto do rótulo, do
/// exemplo e do erro chega pronto do `Translator`.
///
/// # Examples
///
/// ```
/// use daidalos_app::components::TextField;
/// use dioxus::prelude::*;
///
/// fn username_field() -> Element {
///     rsx! {
///         TextField {
///             id: "login-username",
///             label: "Usuário",
///             value: "",
///             autocomplete: "username",
///             error: "Informe seu usuário.".to_owned(),
///             oninput: |_| {},
///         }
///     }
/// }
/// # let mut dom = VirtualDom::new(username_field);
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("aria-invalid=\"true\""));
/// ```
#[component]
pub fn TextField(
    #[props(into)] id: String,
    #[props(into)] label: String,
    #[props(into)] value: String,
    #[props(into)] autocomplete: String,
    #[props(default, into)] placeholder: Option<String>,
    #[props(default, into)] error: Option<String>,
    oninput: EventHandler<String>,
) -> Element {
    let has_error = error.is_some();
    rsx! {
        div { class: "form-field",
            label { class: "form-field__label", r#for: id.clone(), "{label}" }
            TextInput {
                id: id.clone(),
                value,
                input_type: "text",
                autocomplete,
                placeholder,
                has_error,
                oninput,
            }
            FieldError { field_id: id.clone(), text: error }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn field_without_error() -> Element {
        rsx! {
            TextField {
                id: "login-username",
                label: "Usuário",
                value: "mestre",
                autocomplete: "username",
                placeholder: "mestre".to_owned(),
                oninput: |_| {},
            }
        }
    }

    fn field_with_error() -> Element {
        rsx! {
            TextField {
                id: "login-username",
                label: "Usuário",
                value: "",
                autocomplete: "username",
                error: "Informe seu usuário.".to_owned(),
                oninput: |_| {},
            }
        }
    }

    #[test]
    fn label_points_at_the_input() {
        let html = render(field_without_error);
        assert!(html.contains("for=\"login-username\""), "{html}");
        assert!(html.contains("id=\"login-username\""), "{html}");
        assert!(html.contains(">Usuário</label>"), "{html}");
        assert!(html.contains("class=\"text-input\""), "{html}");
        assert!(html.contains("value=\"mestre\""), "{html}");
    }

    #[test]
    fn field_without_error_is_not_invalid() {
        let html = render(field_without_error);
        assert!(!html.contains("aria-invalid=\"true\""), "{html}");
        assert!(!html.contains("aria-describedby"), "{html}");
        assert!(!html.contains("form-field__error"), "{html}");
    }

    #[test]
    fn field_with_error_is_invalid_and_described_by_the_message() {
        let html = render(field_with_error);
        assert!(html.contains("aria-invalid=\"true\""), "{html}");
        assert!(
            html.contains("aria-describedby=\"login-username-error\""),
            "{html}"
        );
        assert!(
            html.contains("id=\"login-username-error\">Informe seu usuário.</p>"),
            "{html}"
        );
    }

    #[test]
    fn error_id_is_the_field_id_with_suffix() {
        assert_eq!(field_error_id("login-password"), "login-password-error");
    }
}
