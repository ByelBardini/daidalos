//! A barra "Próxima abertura": a chave Porta | Janela da ferramenta.

use daidalos_core::document::OpeningKind;
use dioxus::prelude::*;

use crate::i18n::use_translator;

const KINDS: [(OpeningKind, &str); 2] = [
    (OpeningKind::Door, "editor-opening-door"),
    (OpeningKind::Window, "editor-opening-window"),
];

/// A barra com o título e a chave Porta | Janela marcando `kind`. Os cliques
/// nela não chegam ao viewport.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::OpeningStyleBar;
/// use daidalos_app::i18n::Translator;
/// use daidalos_core::document::OpeningKind;
/// use dioxus::prelude::*;
///
/// fn bar() -> Element {
///     rsx! { OpeningStyleBar { title: "Próxima abertura", kind: OpeningKind::Door, on_change: |_| {} } }
/// }
/// # let mut dom = VirtualDom::new(bar);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Janela"));
/// ```
#[component]
pub fn OpeningStyleBar(
    #[props(into)] title: String,
    kind: OpeningKind,
    on_change: EventHandler<OpeningKind>,
) -> Element {
    let translator = use_translator();
    rsx! {
        div {
            class: "style-bar",
            role: "toolbar",
            aria_label: translator.tr("editor-opening-bar"),
            onmousedown: move |event| event.stop_propagation(),
            ondoubleclick: move |event| event.stop_propagation(),
            span { class: "style-bar__title", {title} }
            span { class: "style-bar__divider" }
            div {
                class: "segmented",
                role: "radiogroup",
                aria_label: translator.tr("editor-opening-kind"),
                for (option, key) in KINDS {
                    button {
                        key: "{key}",
                        class: "segmented__option",
                        r#type: "button",
                        role: "radio",
                        aria_checked: (option == kind).to_string(),
                        aria_label: translator.tr(key),
                        onclick: move |_| on_change.call(option),
                        {translator.tr(key)}
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
