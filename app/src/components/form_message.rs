//! Aviso em linha do formulário: ícone + texto com filete de 2 px à esquerda,
//! sem caixa nem fundo — o aviso em caixa foi reprovado por parecer campo.

use dioxus::prelude::*;

use super::{Icon, IconName};

/// O tom do aviso: erro (`destructive`, `role="alert"`) ou neutro (`input`,
/// `role="status"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormMessageTone {
    /// Algo deu errado: "Usuário ou senha incorretos."
    Error,
    /// Informação: "Sua sessão terminou. Entre de novo para continuar."
    Neutral,
}

impl FormMessageTone {
    const fn class(self) -> &'static str {
        match self {
            Self::Error => "form-message form-message--error",
            Self::Neutral => "form-message",
        }
    }

    const fn role(self) -> &'static str {
        match self {
            Self::Error => "alert",
            Self::Neutral => "status",
        }
    }

    const fn icon(self) -> IconName {
        match self {
            Self::Error => IconName::CircleAlert,
            Self::Neutral => IconName::Info,
        }
    }
}

/// Aviso em linha (`p.form-message`) com o texto pronto do `Translator`.
///
/// # Examples
///
/// ```
/// use daidalos_app::components::{FormMessage, FormMessageTone};
/// use dioxus::prelude::*;
///
/// fn wrong_credentials() -> Element {
///     rsx! { FormMessage { tone: FormMessageTone::Error, text: "Usuário ou senha incorretos." } }
/// }
/// # let mut dom = VirtualDom::new(wrong_credentials);
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("role=\"alert\""));
/// ```
#[component]
pub fn FormMessage(tone: FormMessageTone, #[props(into)] text: String) -> Element {
    rsx! {
        p { class: tone.class(), role: tone.role(),
            Icon { name: tone.icon() }
            span { "{text}" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(tone: FormMessageTone, text: &str) -> String {
        let props = FormMessageProps {
            tone,
            text: text.to_owned(),
        };
        let mut dom = VirtualDom::new_with_props(FormMessage, props);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn error_message_is_an_alert() {
        let html = render(FormMessageTone::Error, "Usuário ou senha incorretos.");
        assert!(html.contains("role=\"alert\""), "{html}");
        assert!(
            html.contains("class=\"form-message form-message--error\""),
            "{html}"
        );
        assert!(html.contains("Usuário ou senha incorretos."), "{html}");
        assert!(html.contains("<svg"), "{html}");
    }

    #[test]
    fn neutral_message_is_a_status() {
        let html = render(
            FormMessageTone::Neutral,
            "Sua sessão terminou. Entre de novo para continuar.",
        );
        assert!(html.contains("role=\"status\""), "{html}");
        assert!(html.contains("class=\"form-message\""), "{html}");
        assert!(!html.contains("form-message--error"), "{html}");
    }

    #[test]
    fn each_tone_has_its_own_icon() {
        assert_eq!(FormMessageTone::Error.icon(), IconName::CircleAlert);
        assert_eq!(FormMessageTone::Neutral.icon(), IconName::Info);
    }
}
