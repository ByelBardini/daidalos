//! Botões de segunda ordem: o secundário (contorno, ao lado do principal ou
//! sozinho, como "Cancelar") e o de texto (a ação discreta numa linha de lista).

use dioxus::prelude::*;

use super::icon::{Icon, IconName};

/// Tamanho do botão secundário, cada um uma classe do `theme.css`.
///
/// # Examples
///
/// ```
/// use daidalos_app::components::SecondaryButtonSize;
///
/// assert_eq!(SecondaryButtonSize::default(), SecondaryButtonSize::Regular);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SecondaryButtonSize {
    /// 44 px de altura, a do botão principal: cabeçalho e diálogo.
    #[default]
    Regular,
    /// 32 px de altura: ação numa linha de lista.
    Small,
}

impl SecondaryButtonSize {
    const fn class(self) -> &'static str {
        match self {
            Self::Regular => "secondary-button",
            Self::Small => "secondary-button secondary-button--small",
        }
    }
}

/// Botão secundário (`button.secondary-button`): contorno `input`, texto
/// `label`; ouro no hover. Ícone opcional à esquerda do texto.
///
/// # Examples
///
/// ```
/// use daidalos_app::components::{IconName, SecondaryButton};
/// use dioxus::prelude::*;
///
/// fn new_folder_button() -> Element {
///     rsx! { SecondaryButton { label: "Nova pasta", icon: IconName::Folder } }
/// }
/// # let mut dom = VirtualDom::new(new_folder_button);
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Nova pasta"));
/// ```
#[component]
pub fn SecondaryButton(
    #[props(into)] label: String,
    #[props(default, into)] icon: Option<IconName>,
    #[props(default)] size: SecondaryButtonSize,
    #[props(default)] onclick: Option<EventHandler<MouseEvent>>,
) -> Element {
    rsx! {
        button {
            class: size.class(),
            r#type: "button",
            onclick: move |event| {
                if let Some(callback) = onclick {
                    callback.call(event);
                }
            },
            if let Some(name) = icon {
                Icon { name }
            }
            "{label}"
        }
    }
}

const fn text_button_class(destructive: bool) -> &'static str {
    if destructive {
        "text-button text-button--destructive"
    } else {
        "text-button"
    }
}

/// Botão de texto (`button.text-button`): sem contorno nem fundo, para a ação
/// discreta de uma linha ("Restaurar", "Apagar de vez"). Com `disabled`, não
/// responde ao clique.
///
/// # Examples
///
/// ```
/// use daidalos_app::components::TextButton;
/// use dioxus::prelude::*;
///
/// fn purge_button() -> Element {
///     rsx! { TextButton { label: "Apagar de vez", destructive: true } }
/// }
/// # let mut dom = VirtualDom::new(purge_button);
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("text-button--destructive"));
/// ```
#[component]
pub fn TextButton(
    #[props(into)] label: String,
    #[props(default)] destructive: bool,
    #[props(default)] disabled: bool,
    #[props(default)] onclick: Option<EventHandler<MouseEvent>>,
) -> Element {
    rsx! {
        button {
            class: text_button_class(destructive),
            r#type: "button",
            disabled,
            onclick: move |event| {
                if let Some(callback) = onclick {
                    callback.call(event);
                }
            },
            "{label}"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render_secondary(props: SecondaryButtonProps) -> String {
        let mut dom = VirtualDom::new_with_props(SecondaryButton, props);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn render_text(props: TextButtonProps) -> String {
        let mut dom = VirtualDom::new_with_props(TextButton, props);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn cancel_props() -> SecondaryButtonProps {
        SecondaryButtonProps {
            label: "Cancelar".to_owned(),
            icon: None,
            size: SecondaryButtonSize::Regular,
            onclick: None,
        }
    }

    #[test]
    fn regular_secondary_button_has_only_the_base_class() {
        let html = render_secondary(cancel_props());
        assert!(html.contains("class=\"secondary-button\""), "{html}");
        assert!(html.contains("type=\"button\""), "{html}");
        assert!(html.contains("Cancelar"), "{html}");
        assert!(!html.contains("<svg"), "{html}");
    }

    #[test]
    fn small_secondary_button_has_the_small_class() {
        let html = render_secondary(SecondaryButtonProps {
            size: SecondaryButtonSize::Small,
            ..cancel_props()
        });
        assert!(
            html.contains("class=\"secondary-button secondary-button--small\""),
            "{html}"
        );
    }

    #[test]
    fn icon_comes_before_the_label() {
        let html = render_secondary(SecondaryButtonProps {
            label: "Nova pasta".to_owned(),
            icon: Some(IconName::Folder),
            ..cancel_props()
        });
        let icon = html.find("<svg").expect("the icon is drawn");
        let label = html.find("Nova pasta").expect("the label is shown");
        assert!(icon < label, "{html}");
    }

    #[test]
    fn text_button_variants() {
        let quiet = render_text(TextButtonProps {
            label: "Restaurar".to_owned(),
            destructive: false,
            disabled: false,
            onclick: None,
        });
        assert!(quiet.contains("class=\"text-button\""), "{quiet}");
        let destructive = render_text(TextButtonProps {
            label: "Apagar de vez".to_owned(),
            destructive: true,
            disabled: false,
            onclick: None,
        });
        assert!(
            destructive.contains("class=\"text-button text-button--destructive\""),
            "{destructive}"
        );
        assert!(destructive.contains("type=\"button\""), "{destructive}");
    }

    #[test]
    fn a_disabled_text_button_is_marked_so() {
        let props = |disabled| TextButtonProps {
            label: "Restaurar padrão".to_owned(),
            destructive: false,
            disabled,
            onclick: None,
        };
        assert!(render_text(props(true)).contains(" disabled"));
        assert!(!render_text(props(false)).contains(" disabled"));
    }
}
