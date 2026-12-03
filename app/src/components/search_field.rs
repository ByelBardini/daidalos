//! Campo de busca: lupa à esquerda, o `input[type=search]` e o botão de
//! limpar, que só aparece quando há o que limpar.

use dioxus::prelude::*;

use super::icon::{Icon, IconName};
use super::icon_button::{IconButton, IconButtonSize};

/// Campo de busca (`div.search-input role="search"`). Sem rótulo visível: o
/// `aria_label` dá o nome ao `input`, e o `clear_label` ao botão de limpar.
///
/// # Examples
///
/// ```
/// use daidalos_app::components::SearchField;
/// use dioxus::prelude::*;
///
/// fn map_search() -> Element {
///     rsx! {
///         SearchField {
///             value: "cripta",
///             placeholder: "Buscar por nome ou tag…",
///             aria_label: "Buscar mapas",
///             clear_label: "Limpar busca",
///             oninput: |_| {},
///             on_clear: |()| {},
///         }
///     }
/// }
/// # let mut dom = VirtualDom::new(map_search);
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Limpar busca"));
/// ```
#[component]
pub fn SearchField(
    #[props(into)] value: String,
    #[props(into)] placeholder: String,
    #[props(into)] aria_label: String,
    #[props(into)] clear_label: String,
    oninput: EventHandler<String>,
    on_clear: EventHandler<()>,
) -> Element {
    let has_text = !value.is_empty();
    rsx! {
        div { class: "search-input", role: "search",
            Icon { name: IconName::Search }
            input {
                class: "text-input",
                r#type: "search",
                "aria-label": "{aria_label}",
                placeholder: "{placeholder}",
                value: "{value}",
                oninput: move |event| oninput.call(event.value()),
            }
            if has_text {
                IconButton {
                    icon: IconName::Close,
                    aria_label: clear_label,
                    size: IconButtonSize::Small,
                    onclick: move |_| on_clear.call(()),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[component]
    fn MapSearch(value: String) -> Element {
        rsx! {
            SearchField {
                value,
                placeholder: "Buscar por nome ou tag…",
                aria_label: "Buscar mapas",
                clear_label: "Limpar busca",
                oninput: |_| {},
                on_clear: |()| {},
            }
        }
    }

    fn render_search(value: &str) -> String {
        let props = MapSearchProps {
            value: value.to_owned(),
        };
        let mut dom = VirtualDom::new_with_props(MapSearch, props);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn empty_search_has_no_clear_button() {
        let html = render_search("");
        assert!(!html.contains("Limpar busca"), "{html}");
        assert!(!html.contains("<button"), "{html}");
    }

    #[test]
    fn search_with_text_offers_to_clear_it() {
        let html = render_search("cripta");
        assert!(html.contains("aria-label=\"Limpar busca\""), "{html}");
        assert!(html.contains("value=\"cripta\""), "{html}");
    }

    #[test]
    fn search_is_a_named_search_landmark() {
        let html = render_search("");
        assert!(
            html.contains("<div class=\"search-input\" role=\"search\">"),
            "{html}"
        );
        assert!(html.contains("type=\"search\""), "{html}");
        assert!(html.contains("aria-label=\"Buscar mapas\""), "{html}");
        assert!(
            html.contains("placeholder=\"Buscar por nome ou tag…\""),
            "{html}"
        );
    }
}
