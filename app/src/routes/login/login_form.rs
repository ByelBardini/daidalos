//! O formulário do login: usuário, senha, "Manter conectado" e o botão. A
//! validação é a do `LoginRequest::new` do `daidalos-api` (nenhuma regra
//! repetida aqui); a tela só traduz o erro e a falha na mensagem.

use daidalos_api::auth::{LoginRequest, LoginRequestError};
use dioxus::prelude::*;

use crate::components::{
    CheckboxField, FormMessage, FormMessageTone, PasswordField, PrimaryButton, TextField,
};
use crate::i18n::{Translator, use_translator};
use crate::services::AuthFailure;
use crate::state::SignedOutNotice;

const USERNAME_ID: &str = "login-username";
const PASSWORD_ID: &str = "login-password";
/// Usuário válido para conferir só a senha com o mesmo `LoginRequest::new`,
/// e assim mostrar os dois erros de uma vez (tela `#login-campos-vazios`).
const PASSWORD_PROBE_USERNAME: &str = "mestre";

/// A chave do Fluent do erro de cada campo, depois de um envio recusado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct FieldErrors {
    username: Option<&'static str>,
    password: Option<&'static str>,
}

impl FieldErrors {
    fn of(username: &str, password: &str) -> Self {
        let username_error = LoginRequest::new(username, password, false).err();
        let password_error = LoginRequest::new(PASSWORD_PROBE_USERNAME, password, false).err();
        Self {
            username: username_error.and_then(username_error_key),
            password: password_error.and_then(password_error_key),
        }
    }

    /// O id do primeiro campo inválido, para o foco.
    const fn first_invalid(self) -> Option<&'static str> {
        if self.username.is_some() {
            return Some(USERNAME_ID);
        }
        if self.password.is_some() {
            return Some(PASSWORD_ID);
        }
        None
    }
}

const fn username_error_key(error: LoginRequestError) -> Option<&'static str> {
    match error {
        LoginRequestError::EmptyUsername => Some("auth-error-empty-username"),
        LoginRequestError::UsernameTooLong { .. } => Some("auth-error-username-too-long"),
        LoginRequestError::EmptyPassword | LoginRequestError::PasswordTooLong { .. } => None,
    }
}

const fn password_error_key(error: LoginRequestError) -> Option<&'static str> {
    match error {
        LoginRequestError::EmptyPassword => Some("auth-error-empty-password"),
        LoginRequestError::PasswordTooLong { .. } => Some("auth-error-password-too-long"),
        LoginRequestError::EmptyUsername | LoginRequestError::UsernameTooLong { .. } => None,
    }
}

/// A mensagem de cada falha do auth. Nenhuma cita endereço nem tempo.
const fn failure_key(failure: AuthFailure) -> &'static str {
    match failure {
        AuthFailure::InvalidCredentials => "auth-error-invalid-credentials",
        AuthFailure::RateLimited => "auth-error-rate-limited",
        AuthFailure::Offline => "auth-error-offline",
        AuthFailure::Unauthenticated | AuthFailure::Unexpected => "auth-error-unexpected",
    }
}

const fn notice_key(notice: SignedOutNotice) -> &'static str {
    match notice {
        SignedOutNotice::SessionEnded => "auth-notice-session-ended",
    }
}

fn focus_field(field_id: &str) {
    // Os campos da fase 6 não expõem o `onmounted`; o foco vai pelo DOM.
    document::eval(&format!("document.getElementById('{field_id}')?.focus()"));
}

/// O estado editável do formulário.
#[derive(Clone, Copy)]
struct LoginFields {
    username: Signal<String>,
    password: Signal<String>,
    remember: Signal<bool>,
    errors: Signal<FieldErrors>,
}

impl LoginFields {
    fn use_new() -> Self {
        Self {
            username: use_signal(String::new),
            password: use_signal(String::new),
            remember: use_signal(|| true),
            errors: use_signal(FieldErrors::default),
        }
    }

    /// Valida pelo `LoginRequest::new`: válido, entrega o pedido; inválido,
    /// marca os campos e foca o primeiro.
    fn submit(mut self, on_submit: EventHandler<LoginRequest>) {
        let username = (self.username)();
        let password = (self.password)();
        let request = LoginRequest::new(username.as_str(), password.as_str(), (self.remember)());
        let Ok(request) = request else {
            let errors = FieldErrors::of(&username, &password);
            self.errors.set(errors);
            if let Some(field_id) = errors.first_invalid() {
                focus_field(field_id);
            }
            return;
        };
        self.errors.set(FieldErrors::default());
        on_submit.call(request);
    }

    fn set_username(mut self, value: String) {
        self.username.set(value);
    }

    fn set_password(mut self, value: String) {
        self.password.set(value);
    }

    fn set_remember(mut self, checked: bool) {
        self.remember.set(checked);
    }

    /// Usuário ou senha recusados: o usuário fica, a senha sai e ganha o foco.
    fn clear_refused_password(mut self) {
        self.password.set(String::new());
        focus_field(PASSWORD_ID);
    }
}

/// O aviso em linha acima dos campos: a falha do último envio ou, sem ela, o
/// motivo de ter caído no login.
#[component]
fn LoginNotice(failure: Option<AuthFailure>, notice: Option<SignedOutNotice>) -> Element {
    let translator = use_translator();
    if let Some(failure) = failure {
        return rsx! { FormMessage { tone: FormMessageTone::Error, text: translator.tr(failure_key(failure)) } };
    }
    let Some(notice) = notice else {
        return rsx! {};
    };
    rsx! { FormMessage { tone: FormMessageTone::Neutral, text: translator.tr(notice_key(notice)) } }
}

fn error_text(translator: &Translator, key: Option<&'static str>) -> Option<String> {
    key.map(|key| translator.tr(key))
}

/// O formulário (`form.login-form`). Envia o `LoginRequest` já validado;
/// com `busy`, o botão fica desabilitado em "Entrando…" e o form `aria-busy`.
#[component]
pub(super) fn LoginForm(
    notice: Option<SignedOutNotice>,
    failure: Option<AuthFailure>,
    busy: bool,
    on_submit: EventHandler<LoginRequest>,
) -> Element {
    let translator = use_translator();
    let fields = LoginFields::use_new();
    use_effect(use_reactive!(|failure, busy| {
        if !busy && failure == Some(AuthFailure::InvalidCredentials) {
            fields.clear_refused_password();
        }
    }));
    let errors = (fields.errors)();
    rsx! {
        form {
            class: "login-form",
            novalidate: true,
            "aria-busy": "{busy}",
            onsubmit: move |event: FormEvent| {
                event.prevent_default();
                fields.submit(on_submit);
            },
            LoginNotice { failure, notice }
            TextField {
                id: USERNAME_ID,
                label: translator.tr("auth-username-label"),
                value: (fields.username)(),
                autocomplete: "username",
                placeholder: translator.tr("auth-username-placeholder"),
                error: error_text(&translator, errors.username),
                oninput: move |value| fields.set_username(value),
            }
            PasswordField {
                id: PASSWORD_ID,
                label: translator.tr("auth-password-label"),
                value: (fields.password)(),
                error: error_text(&translator, errors.password),
                show_label: translator.tr("auth-password-show"),
                hide_label: translator.tr("auth-password-hide"),
                oninput: move |value| fields.set_password(value),
            }
            CheckboxField {
                checked: (fields.remember)(),
                label: translator.tr("auth-remember"),
                onchange: move |checked| fields.set_remember(checked),
            }
            PrimaryButton {
                label: translator.tr("auth-submit"),
                busy_label: translator.tr("auth-submit-busy"),
                busy,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_empty_fields_are_reported_at_once() {
        let errors = FieldErrors::of("  ", "");
        assert_eq!(errors.username, Some("auth-error-empty-username"));
        assert_eq!(errors.password, Some("auth-error-empty-password"));
        assert_eq!(errors.first_invalid(), Some(USERNAME_ID));
    }

    #[test]
    fn only_the_invalid_field_is_reported() {
        let errors = FieldErrors::of("mestre", &"x".repeat(257));
        assert_eq!(errors.username, None);
        assert_eq!(errors.password, Some("auth-error-password-too-long"));
        assert_eq!(errors.first_invalid(), Some(PASSWORD_ID));
    }

    #[test]
    fn valid_fields_report_nothing() {
        assert_eq!(FieldErrors::of("mestre", "dedalo"), FieldErrors::default());
    }

    #[test]
    fn server_side_failures_share_one_generic_message() {
        assert_eq!(
            failure_key(AuthFailure::Unauthenticated),
            "auth-error-unexpected"
        );
        assert_eq!(
            failure_key(AuthFailure::Unexpected),
            "auth-error-unexpected"
        );
    }
}
