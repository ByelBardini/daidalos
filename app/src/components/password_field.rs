//! Campo de senha: o campo de texto com o botão de olho que alterna entre
//! esconder e mostrar o que foi digitado.

use dioxus::prelude::*;

use super::text_field::{FieldError, TextInput};
use super::{IconButton, IconName};

/// O `type` do `input` e o ícone do botão para o estado de "senha à mostra".
const fn reveal_state(revealed: bool) -> (&'static str, IconName) {
    if revealed {
        ("text", IconName::EyeOff)
    } else {
        ("password", IconName::Eye)
    }
}

/// Campo de senha (`div.form-field` com `div.password-input`). Começa
/// escondida; o botão de olho alterna e diz a ação seguinte no `aria-label`
/// (`show_label` / `hide_label`, prontos do `Translator`).
///
/// # Examples
///
/// ```
/// use daidalos_app::components::PasswordField;
/// use dioxus::prelude::*;
///
/// fn password_field() -> Element {
///     rsx! {
///         PasswordField {
///             id: "login-password",
///             label: "Senha",
///             value: "",
///             show_label: "Mostrar senha",
///             hide_label: "Ocultar senha",
///             oninput: |_| {},
///         }
///     }
/// }
/// # let mut dom = VirtualDom::new(password_field);
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("type=\"password\""));
/// ```
#[component]
pub fn PasswordField(
    #[props(into)] id: String,
    #[props(into)] label: String,
    #[props(into)] value: String,
    #[props(default, into)] error: Option<String>,
    oninput: EventHandler<String>,
    #[props(into)] show_label: String,
    #[props(into)] hide_label: String,
) -> Element {
    let mut revealed = use_signal(|| false);
    let (input_type, icon) = reveal_state(revealed());
    let toggle_label = if revealed() { hide_label } else { show_label };
    let has_error = error.is_some();
    rsx! {
        div { class: "form-field",
            label { class: "form-field__label", r#for: id.clone(), "{label}" }
            div { class: "password-input",
                TextInput {
                    id: id.clone(),
                    value,
                    input_type,
                    autocomplete: "current-password",
                    placeholder: None,
                    has_error,
                    oninput,
                }
                IconButton {
                    icon,
                    aria_label: toggle_label,
                    onclick: move |_| revealed.toggle(),
                }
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

    fn empty_password() -> Element {
        rsx! {
            PasswordField {
                id: "login-password",
                label: "Senha",
                value: "",
                show_label: "Mostrar senha",
                hide_label: "Ocultar senha",
                oninput: |_| {},
            }
        }
    }

    fn missing_password() -> Element {
        rsx! {
            PasswordField {
                id: "login-password",
                label: "Senha",
                value: "",
                error: "Informe sua senha.".to_owned(),
                show_label: "Mostrar senha",
                hide_label: "Ocultar senha",
                oninput: |_| {},
            }
        }
    }

    #[test]
    fn starts_hidden_with_the_show_button() {
        let html = render(empty_password);
        assert!(html.contains("type=\"password\""), "{html}");
        assert!(html.contains("autocomplete=\"current-password\""), "{html}");
        assert!(html.contains("aria-label=\"Mostrar senha\""), "{html}");
        assert!(html.contains("class=\"password-input\""), "{html}");
        assert!(html.contains("for=\"login-password\""), "{html}");
    }

    #[test]
    fn toggle_does_not_submit_the_form() {
        let html = render(empty_password);
        assert!(html.contains("type=\"button\""), "{html}");
    }

    #[test]
    fn missing_password_is_invalid_and_described() {
        let html = render(missing_password);
        assert!(html.contains("aria-invalid=\"true\""), "{html}");
        assert!(
            html.contains("aria-describedby=\"login-password-error\""),
            "{html}"
        );
        assert!(html.contains(">Informe sua senha.</p>"), "{html}");
    }

    #[test]
    fn revealed_password_is_plain_text_with_the_eye_off_icon() {
        assert_eq!(reveal_state(true), ("text", IconName::EyeOff));
        assert_eq!(reveal_state(false), ("password", IconName::Eye));
    }
}
