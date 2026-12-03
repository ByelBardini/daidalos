//! Botão principal: fundo `primary`, um por tela. Ocupado, fica desabilitado e
//! troca o texto (`"Entrar"` → `"Entrando…"`).

use dioxus::prelude::*;

/// O `type` do botão: envia o formulário em volta ou é só um botão.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PrimaryButtonKind {
    /// `type="submit"`: o `onsubmit` do formulário faz o trabalho.
    #[default]
    Submit,
    /// `type="button"`: o `onclick` faz o trabalho ("Tentar agora").
    Button,
}

impl PrimaryButtonKind {
    const fn html_type(self) -> &'static str {
        match self {
            Self::Submit => "submit",
            Self::Button => "button",
        }
    }
}

const fn primary_button_class(inline: bool, destructive: bool) -> &'static str {
    match (inline, destructive) {
        (true, true) => "primary-button primary-button--inline primary-button--destructive",
        (true, false) => "primary-button primary-button--inline",
        (false, true) => "primary-button primary-button--destructive",
        (false, false) => "primary-button",
    }
}

/// Botão principal (`button.primary-button`). Largura toda por padrão;
/// `inline` o encolhe ao texto. Com `busy`, desabilitado e com `busy_label`.
/// `destructive` só no diálogo que confirma o que não tem volta (o diálogo é a
/// tela, então segue sendo o único principal).
///
/// # Examples
///
/// ```
/// use daidalos_app::components::PrimaryButton;
/// use dioxus::prelude::*;
///
/// fn sign_in_button() -> Element {
///     rsx! { PrimaryButton { label: "Entrar", busy_label: "Entrando…".to_owned(), busy: true } }
/// }
/// # let mut dom = VirtualDom::new(sign_in_button);
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Entrando…"));
/// ```
#[component]
pub fn PrimaryButton(
    #[props(into)] label: String,
    #[props(default, into)] busy_label: Option<String>,
    #[props(default)] busy: bool,
    #[props(default)] kind: PrimaryButtonKind,
    #[props(default)] inline: bool,
    #[props(default)] destructive: bool,
    #[props(default)] onclick: Option<EventHandler<MouseEvent>>,
) -> Element {
    let text = match (busy, busy_label) {
        (true, Some(busy_text)) => busy_text,
        _ => label,
    };
    rsx! {
        button {
            class: primary_button_class(inline, destructive),
            r#type: kind.html_type(),
            disabled: busy,
            onclick: move |event| {
                if let Some(callback) = onclick {
                    callback.call(event);
                }
            },
            "{text}"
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

    fn idle_sign_in() -> Element {
        rsx! { PrimaryButton { label: "Entrar", busy_label: "Entrando…".to_owned() } }
    }

    fn busy_sign_in() -> Element {
        rsx! { PrimaryButton { label: "Entrar", busy_label: "Entrando…".to_owned(), busy: true } }
    }

    fn purge_for_good() -> Element {
        rsx! { PrimaryButton { label: "Apagar de vez", kind: PrimaryButtonKind::Button, inline: true, destructive: true } }
    }

    fn retry_now() -> Element {
        rsx! { PrimaryButton { label: "Tentar agora", kind: PrimaryButtonKind::Button, inline: true } }
    }

    #[test]
    fn idle_button_submits_with_its_label() {
        let html = render(idle_sign_in);
        assert!(html.contains("type=\"submit\""), "{html}");
        assert!(html.contains(">Entrar</button>"), "{html}");
        assert!(!html.contains("disabled"), "{html}");
    }

    #[test]
    fn busy_button_is_disabled_and_says_so() {
        let html = render(busy_sign_in);
        assert!(html.contains(" disabled"), "{html}");
        assert!(html.contains(">Entrando…</button>"), "{html}");
    }

    #[test]
    fn inline_plain_button_shrinks_and_does_not_submit() {
        let html = render(retry_now);
        assert!(html.contains("type=\"button\""), "{html}");
        assert!(
            html.contains("class=\"primary-button primary-button--inline\""),
            "{html}"
        );
    }

    #[test]
    fn destructive_button_gets_the_destructive_class() {
        let html = render(purge_for_good);
        assert!(
            html.contains(
                "class=\"primary-button primary-button--inline primary-button--destructive\""
            ),
            "{html}"
        );
    }
}
