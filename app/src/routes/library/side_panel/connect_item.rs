//! O item "Conectar ao Claude" do painel e o diálogo que ele abre. Como o
//! "Kits", ele só aparece com o link no contexto ([`use_connect_link`]).

use dioxus::prelude::*;

use super::super::connect_dialog::ConnectDialog;
use crate::components::{Icon, IconName};
use crate::i18n::use_translator;
use crate::services::running_program_path;

/// O que o item "Conectar ao Claude" faz.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct ConnectLink {
    open: Callback<()>,
}

/// Põe o item no painel e devolve se o diálogo está aberto, para o
/// [`ConnectHost`].
pub(in crate::routes::library) fn use_connect_link() -> Signal<bool> {
    let mut open = use_signal(|| false);
    let ask = use_callback(move |()| open.set(true));
    use_context_provider(|| ConnectLink { open: ask });
    open
}

/// O diálogo enquanto `open`.
#[component]
pub(in crate::routes::library) fn ConnectHost(open: Signal<bool>) -> Element {
    let mut open = open;
    rsx! {
        if open() {
            ConnectDialog { exe_path: running_program_path(), on_close: move |()| open.set(false) }
        }
    }
}

/// "Conectar ao Claude", abaixo de "Kits": clique e Enter abrem o diálogo.
#[component]
pub(super) fn ConnectItem(link: ConnectLink) -> Element {
    let translator = use_translator();
    let name = translator.tr("connect-side-panel");
    rsx! {
        li {
            id: "{ITEM_ID}",
            class: "side-item",
            role: "button",
            tabindex: "0",
            "aria-haspopup": "dialog",
            onclick: move |_| link.open.call(()),
            onkeydown: move |event: KeyboardEvent| {
                if event.key() == Key::Enter {
                    link.open.call(());
                }
            },
            Icon { name: IconName::Info }
            span { class: "side-item__name", title: "{name}", {name.clone()} }
        }
    }
}

const ITEM_ID: &str = "library-side-connect";

#[cfg(test)]
mod tests;
