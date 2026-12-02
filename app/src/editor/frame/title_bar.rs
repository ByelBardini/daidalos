//! Barra de título da moldura: a marca, o caminho até o mapa e desfazer/refazer.

use dioxus::prelude::*;

use crate::components::{IconButton, IconName};
use crate::i18n::use_translator;

const BRAND_ICON: Asset = asset!("/assets/brand/daidalos-icon.svg");

/// Barra de título sem documento: "Biblioteca / Mapa sem nome", desfazer e
/// refazer desabilitados (a pilha de comandos chega com o documento do mapa).
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::TitleBar;
/// use daidalos_app::i18n::Translator;
/// use dioxus::prelude::*;
///
/// fn title() -> Element {
///     rsx! { TitleBar {} }
/// }
/// # let mut dom = VirtualDom::new(title);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Mapa sem nome"));
/// ```
#[component]
pub fn TitleBar() -> Element {
    let translator = use_translator();
    rsx! {
        header { class: "title-bar",
            img {
                class: "title-bar__brand",
                src: BRAND_ICON,
                alt: translator.tr("app-name"),
            }
            p { class: "title-bar__path",
                span { class: "title-bar__library", {translator.tr("editor-breadcrumb-library")} }
                span { class: "title-bar__map", {translator.tr("editor-untitled-map")} }
            }
            div { class: "title-bar__actions",
                IconButton {
                    icon: IconName::Undo,
                    aria_label: translator.tr("editor-undo"),
                    disabled: true,
                }
                IconButton {
                    icon: IconName::Redo,
                    aria_label: translator.tr("editor-redo"),
                    disabled: true,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Translator;

    fn render_title() -> String {
        let mut dom = VirtualDom::new(TitleBar);
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn shows_the_untitled_map_inside_the_library() {
        let html = render_title();
        assert!(
            html.contains("<span class=\"title-bar__library\">Biblioteca</span>"),
            "{html}"
        );
        assert!(
            html.contains("<span class=\"title-bar__map\">Mapa sem nome</span>"),
            "{html}"
        );
    }

    #[test]
    fn undo_and_redo_are_disabled() {
        let html = render_title();
        for label in ["Desfazer (Ctrl+Z)", "Refazer (Ctrl+Y)"] {
            let button = html
                .split("<button")
                .find(|piece| piece.contains(label))
                .expect("the title bar renders both history buttons");
            assert!(button.contains(" disabled"), "{label} enabled: {html}");
        }
    }

    #[test]
    fn brand_icon_is_named_for_screen_readers() {
        let html = render_title();
        assert!(html.contains("alt=\"Daidalos\""), "{html}");
    }
}
