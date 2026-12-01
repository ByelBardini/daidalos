//! Botão só com ícone. O nome acessível é obrigatório: sem texto visível, o
//! `aria-label` é o que o leitor de tela diz (design system, interface.md).

use dioxus::prelude::*;

use super::icon::{Icon, IconName};

/// Tamanho do botão de ícone, cada um uma classe do `theme.css`.
///
/// # Examples
///
/// ```
/// use daidalos_app::components::IconButtonSize;
///
/// assert_eq!(IconButtonSize::default(), IconButtonSize::Regular);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IconButtonSize {
    /// 36 × 36, ícone de 16 px: barra de título.
    #[default]
    Regular,
    /// 28 × 28, ícone de 16 px: ação no título de um painel.
    Small,
    /// 52 × 44, ícone de 20 px: barra de ferramentas do editor; ativo em ouro
    /// com o traço de 2 px na borda esquerda (`aria-pressed="true"`).
    Tool,
}

impl IconButtonSize {
    const fn class(self) -> &'static str {
        match self {
            Self::Regular => "icon-button",
            Self::Small => "icon-button icon-button--small",
            Self::Tool => "icon-button icon-button--tool",
        }
    }
}

/// Botão de ícone com `aria-label` obrigatório (`"Desfazer (Ctrl+Z)"`).
/// `pressed` liga o `aria-pressed` dos botões que alternam (ferramenta ativa).
///
/// # Examples
///
/// ```
/// use daidalos_app::components::{IconButton, IconName};
/// use daidalos_app::i18n::Translator;
/// use dioxus::prelude::*;
///
/// fn undo_button(translator: &Translator) -> Element {
///     rsx! { IconButton { icon: IconName::Undo, aria_label: translator.tr("editor-undo"), disabled: true } }
/// }
/// # let mut dom = VirtualDom::new(|| undo_button(&Translator::pt_br().expect("pt-BR loads")));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("aria-label=\"Desfazer (Ctrl+Z)\""));
/// ```
#[component]
pub fn IconButton(
    icon: IconName,
    aria_label: String,
    #[props(default)] disabled: bool,
    #[props(default)] pressed: Option<bool>,
    #[props(default)] size: IconButtonSize,
    #[props(default)] onclick: Option<EventHandler<MouseEvent>>,
) -> Element {
    rsx! {
        button {
            class: size.class(),
            r#type: "button",
            aria_label,
            aria_pressed: pressed.map(|is_pressed| is_pressed.to_string()),
            disabled,
            onclick: move |event| {
                if let Some(callback) = onclick {
                    callback.call(event);
                }
            },
            Icon { name: icon }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render_button(props: IconButtonProps) -> String {
        let mut dom = VirtualDom::new_with_props(IconButton, props);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn undo_props() -> IconButtonProps {
        IconButtonProps {
            icon: IconName::Undo,
            aria_label: "Desfazer (Ctrl+Z)".to_owned(),
            disabled: false,
            pressed: None,
            size: IconButtonSize::Regular,
            onclick: None,
        }
    }

    #[test]
    fn disabled_button_carries_label_and_disabled() {
        let html = render_button(IconButtonProps {
            disabled: true,
            ..undo_props()
        });
        assert!(html.starts_with("<button"), "{html}");
        assert!(html.contains("aria-label=\"Desfazer (Ctrl+Z)\""), "{html}");
        assert!(html.contains(" disabled"), "{html}");
        assert!(
            html.contains("aria-hidden=\"true\""),
            "the icon inside must be hidden: {html}"
        );
    }

    #[test]
    fn enabled_button_has_no_disabled_attribute() {
        let html = render_button(undo_props());
        assert!(!html.contains("disabled"), "{html}");
        assert!(!html.contains("aria-pressed"), "{html}");
    }

    #[test]
    fn pressed_tool_button_says_so() {
        let html = render_button(IconButtonProps {
            icon: IconName::Wall,
            aria_label: "Parede (W)".to_owned(),
            pressed: Some(true),
            size: IconButtonSize::Tool,
            ..undo_props()
        });
        assert!(html.contains("aria-pressed=\"true\""), "{html}");
        assert!(
            html.contains("class=\"icon-button icon-button--tool\""),
            "{html}"
        );
    }

    #[test]
    fn button_does_not_submit_forms() {
        assert!(render_button(undo_props()).contains("type=\"button\""));
    }
}
