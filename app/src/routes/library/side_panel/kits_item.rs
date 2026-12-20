//! O item "Kits" do painel e o painel da biblioteca fora dela (na rota
//! `/kits`). A navegação chega pelo [`KitsLink`] do contexto: sem ele, o item
//! não aparece.

use dioxus::core::spawn_forever;
use dioxus::prelude::*;

use super::super::LibraryEvents;
use super::super::item_menu::use_library_actions;
use super::SidePanel;
use super::connect_item::{ConnectHost, use_connect_link};
use crate::components::{Icon, IconName};
use crate::i18n::use_translator;
use crate::routes::Route;
use crate::state::{LibraryDriver, LibraryPlace, LibraryView};

/// O que o item "Kits" faz e se é ele o lugar aberto.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct KitsLink {
    pub(super) open: Callback<()>,
    pub(super) current: bool,
}

/// Põe o item "Kits" no painel da biblioteca, levando a `/kits`.
pub(in crate::routes::library) fn use_kits_link() {
    use_context_provider(|| KitsLink {
        open: Callback::new(|()| {
            navigator().push(Route::Kits {});
        }),
        current: false,
    });
}

/// Volta à biblioteca abrindo o lugar dado. A leitura roda na raiz: a rota que
/// chamou desmonta com a troca e levaria a tarefa junto.
pub(in crate::routes) fn use_back_to_library() -> Callback<LibraryPlace> {
    let driver = use_context::<LibraryDriver>();
    use_callback(move |place: LibraryPlace| {
        let driver = driver.clone();
        spawn_forever(async move { driver.open(place).await });
        navigator().push(Route::Library {});
    })
}

/// O painel da biblioteca com "Kits" como o item aberto: pastas, tags e lixeira
/// levam de volta a `/`.
#[component]
pub(in crate::routes) fn KitsSidePanel() -> Element {
    let view = use_context::<Signal<LibraryView>>();
    let back = use_back_to_library();
    use_context_provider(|| KitsLink {
        open: Callback::new(|()| {}),
        current: true,
    });
    let on = use_hook(|| navigating_events(back));
    let actions = use_library_actions(&on);
    let connecting = use_connect_link();
    rsx! {
        SidePanel { view: view(), actions }
        ConnectHost { open: connecting }
    }
}

/// O painel só navega: as ações de item não têm onde nascer nele, e não há o
/// que arrastar até uma pasta.
fn navigating_events(back: Callback<LibraryPlace>) -> LibraryEvents {
    LibraryEvents {
        open_place: EventHandler::new(move |place| back.call(place)),
        search: EventHandler::new(|_| {}),
        sort: EventHandler::new(|_| {}),
        open_map: EventHandler::new(|_| {}),
        create: EventHandler::new(|_| {}),
        rename: EventHandler::new(|_| {}),
        move_item: EventHandler::new(|_| {}),
        duplicate_map: EventHandler::new(|_| {}),
        trash_item: EventHandler::new(|_| {}),
        set_tags: EventHandler::new(|_| {}),
        rename_tag: EventHandler::new(|_| {}),
        delete_tag: EventHandler::new(|_| {}),
        restore: EventHandler::new(|_| {}),
        purge: EventHandler::new(|_| {}),
        empty_trash: EventHandler::new(|()| {}),
        retry: EventHandler::new(|()| {}),
    }
}

/// "Kits", acima da Lixeira: clique e Enter abrem.
#[component]
pub(super) fn KitsItem(link: KitsLink) -> Element {
    let translator = use_translator();
    let name = translator.tr("kits-side-panel");
    rsx! {
        li {
            id: "{ITEM_ID}",
            class: "side-item",
            role: "link",
            tabindex: "0",
            "aria-current": link.current.then_some("page"),
            onclick: move |_| link.open.call(()),
            onkeydown: move |event: KeyboardEvent| {
                if event.key() == Key::Enter {
                    link.open.call(());
                }
            },
            Icon { name: IconName::Object }
            span { class: "side-item__name", title: "{name}", {name.clone()} }
        }
    }
}

const ITEM_ID: &str = "library-side-kits";
