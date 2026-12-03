//! O menu do botão direito no espaço vazio da área: criar mapa ou pasta na
//! pasta aberta, os mesmos dois botões do cabeçalho.

use dioxus::prelude::*;

use super::item_menu::{LibraryActions, LibraryOverlay, MenuLayer, MenuPoint};
use super::new_item_dialog::NewItemKind;
use crate::components::ActionMenuItem;
use crate::i18n::use_translator;
use crate::state::{LibraryPlace, LibraryView, LoadState};

/// Onde o botão direito no vazio cria: a pasta aberta e a busca, os lugares
/// que mostram "Nova pasta" e "Novo mapa" no cabeçalho, já lidos.
pub(super) fn area_creates(view: &LibraryView) -> bool {
    view.load == LoadState::Ready
        && matches!(
            view.place,
            LibraryPlace::Folder(_) | LibraryPlace::Search(_)
        )
}

/// O botão direito na área: abre o menu de criar no cursor. Fora dos lugares
/// que criam, fica o menu do sistema.
pub(super) fn open_area_menu(actions: &LibraryActions, creates: bool, event: &MouseEvent) {
    if !creates {
        return;
    }
    event.prevent_default();
    actions.open_at(LibraryOverlay::AreaMenu, MenuPoint::of(event));
}

/// "Novo mapa" e "Nova pasta": cada um abre o diálogo de criar.
#[component]
pub(super) fn AreaMenu(actions: LibraryActions) -> Element {
    let translator = use_translator();
    let create = |key: &str, kind: NewItemKind| ActionMenuItem {
        label: translator.tr(key),
        shortcut: None,
        destructive: false,
        on_select: EventHandler::new(move |()| actions.open(LibraryOverlay::NewItem(kind))),
    };
    let items = vec![
        create("library-new-map", NewItemKind::Map),
        create("library-new-folder", NewItemKind::Folder),
    ];
    rsx! {
        MenuLayer {
            label: translator.tr("library-area-menu"),
            items,
            actions,
            on_close: move |()| actions.close(),
        }
    }
}

#[cfg(test)]
mod tests {
    use daidalos_api::library::FolderId;

    use super::*;
    use crate::routes::library::fixtures::dom_events::{mount, mouse, rerender};
    use crate::routes::library::fixtures::{EventLog, ravenloft_view, screen_dom};

    #[test]
    fn only_a_ready_folder_or_search_creates() {
        let mut view = ravenloft_view();
        assert!(area_creates(&view));
        view.place = LibraryPlace::Folder(Some(FolderId::new("castelo")));
        assert!(area_creates(&view));
        view.place = LibraryPlace::Trash;
        assert!(!area_creates(&view));
        view.place = LibraryPlace::Folder(None);
        view.load = LoadState::Loading;
        assert!(!area_creates(&view));
    }

    #[test]
    fn right_click_on_the_area_offers_new_map_and_new_folder() {
        let mut dom = screen_dom(ravenloft_view(), &EventLog::default());
        let listeners = mount(&mut dom);
        let area = *listeners
            .of("contextmenu")
            .first()
            .expect("the area listens to the right click");
        mouse(&dom, "contextmenu", area);
        rerender(&mut dom);
        let html = dioxus_ssr::render(&dom);
        let menu = html
            .split("aria-label=\"Criar na biblioteca\"")
            .nth(1)
            .expect("the area menu is open");
        let new_map = menu.find("Novo mapa").expect("new map");
        let new_folder = menu.find("Nova pasta").expect("new folder");
        assert!(new_map < new_folder, "{menu}");
        assert!(html.contains("class=\"menu-at-cursor\""), "{html}");
    }

    #[test]
    fn choosing_new_folder_opens_its_dialog() {
        let mut dom = screen_dom(ravenloft_view(), &EventLog::default());
        let listeners = mount(&mut dom);
        let area = *listeners.of("contextmenu").first().expect("area");
        mouse(&dom, "contextmenu", area);
        let opened = rerender(&mut dom);
        let folder_line = *opened.of("click").last().expect("the menu lines");
        mouse(&dom, "click", folder_line);
        rerender(&mut dom);
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("role=\"dialog\""), "{html}");
        assert!(html.contains("Nova pasta"), "{html}");
        assert!(!html.contains("menu-at-cursor"), "{html}");
    }
}
