//! Seção de um painel lateral (Camadas, Grid): título em caixa alta espaçada,
//! uma ação opcional à direita do título e o conteúdo abaixo.

use dioxus::prelude::*;

/// Seção de painel com o título em `<h2>` e os filhos abaixo. `action` entra
/// no fim da linha do título (o "+" de Camadas).
///
/// # Examples
///
/// ```
/// use daidalos_app::components::PanelSection;
/// use daidalos_app::i18n::Translator;
/// use dioxus::prelude::*;
///
/// fn layers_panel(translator: &Translator) -> Element {
///     rsx! {
///         PanelSection { title: translator.tr("editor-panel-layers"),
///             p { {translator.tr("editor-layers-empty")} }
///         }
///     }
/// }
/// # let mut dom = VirtualDom::new(|| layers_panel(&Translator::pt_br().expect("pt-BR loads")));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Nenhuma camada ainda."));
/// ```
#[component]
pub fn PanelSection(
    title: String,
    #[props(default)] action: Option<Element>,
    children: Element,
) -> Element {
    rsx! {
        section { class: "panel-section",
            h2 { class: "panel-section__title",
                span { {title} }
                if let Some(action) = action {
                    {action}
                }
            }
            {children}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::{IconButton, IconButtonSize, IconName};
    use crate::i18n::Translator;

    fn translator() -> Translator {
        Translator::pt_br().expect("the embedded pt-BR files load")
    }

    #[component]
    fn LayersPanel() -> Element {
        let translator = translator();
        rsx! {
            PanelSection { title: translator.tr("editor-panel-layers"),
                p { {translator.tr("editor-layers-empty")} }
            }
        }
    }

    #[component]
    fn LayersPanelWithAction() -> Element {
        let translator = translator();
        rsx! {
            PanelSection {
                title: translator.tr("editor-panel-layers"),
                action: rsx! {
                    IconButton {
                        icon: IconName::Plus,
                        aria_label: translator.tr("editor-layers-new"),
                        disabled: true,
                        size: IconButtonSize::Small,
                    }
                },
                p { {translator.tr("editor-layers-empty")} }
            }
        }
    }

    fn render(root: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(root);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn title_goes_in_an_h2_and_children_follow() {
        let html = render(LayersPanel);
        assert!(
            html.starts_with("<section class=\"panel-section\">"),
            "{html}"
        );
        assert!(
            html.contains("<h2 class=\"panel-section__title\"><span>Camadas</span></h2>"),
            "{html}"
        );
        assert!(
            html.contains("</h2><p>Nenhuma camada ainda.</p></section>"),
            "{html}"
        );
    }

    #[test]
    fn action_sits_inside_the_title_row() {
        let html = render(LayersPanelWithAction);
        assert!(html.contains("<span>Camadas</span><button"), "{html}");
        assert!(
            html.contains("aria-label=\"Nova camada (na fase 1)\""),
            "{html}"
        );
        assert!(html.contains("</button></h2><p>"), "{html}");
    }
}
