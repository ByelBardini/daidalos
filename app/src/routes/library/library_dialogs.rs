//! O diálogo aberto sobre a biblioteca, com o que cada um precisa da vista, e
//! o que ele pede ao ser confirmado. Fecha antes de pedir: a falha volta como
//! aviso no topo da área.

use daidalos_api::library::{MapId, TagId};
use dioxus::prelude::*;

use super::item_menu::{LibraryActions, LibraryOverlay};
use super::move_dialog::{MoveDialog, MoveRequest, item_location, item_name};
use super::new_item_dialog::{NewItemDialog, RenameTagDialog};
use super::tags_dialog::{MapTagsDialog, SetTagsRequest};
use super::trash_confirm_dialog::{DeleteTagDialog, TrashConfirmDialog, folder_contents};
use crate::i18n::{Translator, use_translator};
use crate::state::{LibraryItem, LibraryView, move_targets};

/// O diálogo aberto agora, com o que ele precisa da vista. Item que sumiu da
/// vista (outra janela apagou) fecha o diálogo em silêncio: não há o que mostrar.
#[component]
pub(super) fn LibraryDialogs(view: LibraryView, actions: LibraryActions) -> Element {
    let translator = use_translator();
    let overlay = actions.overlay.read().clone();
    let on = actions.on;
    let close = move |()| actions.close();
    match overlay {
        LibraryOverlay::NewItem(kind) => rsx! {
            NewItemDialog { kind, place_name: open_folder_name(&translator, &view), on_create: on.create, on_close: close }
        },
        LibraryOverlay::Move(item) => {
            let Some(name) = item_name(&view, &item) else {
                return rsx! {};
            };
            let here = item_location(&view, &item);
            let targets = move_targets(&view, &item);
            let on_move = move |to| {
                actions.close();
                on.move_item.call(MoveRequest {
                    item: item.clone(),
                    to,
                });
            };
            rsx! { MoveDialog { item_name: name, here, targets, on_move, on_close: close } }
        }
        LibraryOverlay::Tags(map) => tags_dialog(&view, &map, &actions),
        LibraryOverlay::TrashFolder(folder) => {
            let Some(name) = item_name(&view, &LibraryItem::Folder(folder.clone())) else {
                return rsx! {};
            };
            let (maps, folders) = folder_contents(&view.folders.folders, &folder);
            let on_confirm = move |()| {
                actions.close();
                on.trash_item.call(LibraryItem::Folder(folder.clone()));
            };
            rsx! { TrashConfirmDialog { folder_name: name, maps, folders, on_confirm, on_close: close } }
        }
        LibraryOverlay::RenameTag(tag) | LibraryOverlay::DeleteTag(tag) => {
            tag_dialog(&view, &tag, &actions)
        }
        LibraryOverlay::Closed
        | LibraryOverlay::Menu(_)
        | LibraryOverlay::AreaMenu
        | LibraryOverlay::Rename(_) => rsx! {},
    }
}

/// O nome da pasta aberta (onde nasce o que se cria); na raiz, "Biblioteca".
fn open_folder_name(translator: &Translator, view: &LibraryView) -> String {
    let folder = view.current_folder().map(LibraryItem::Folder);
    folder
        .and_then(|folder| item_name(view, &folder))
        .unwrap_or_else(|| translator.tr("library-crumb-library"))
}

fn tags_dialog(view: &LibraryView, map: &MapId, actions: &LibraryActions) -> Element {
    let actions = *actions;
    let Some(summary) = view.maps.iter().find(|summary| summary.id == *map) else {
        return rsx! {};
    };
    let map = map.clone();
    let on_save = move |names| {
        actions.close();
        actions.on.set_tags.call(SetTagsRequest {
            map: map.clone(),
            names,
        });
    };
    rsx! {
        MapTagsDialog {
            map_name: summary.name.as_str().to_owned(),
            tags: view.tags.clone(),
            marked: summary.tags.clone(),
            on_save,
            on_close: move |()| actions.close(),
        }
    }
}

/// "Renomear tag" ou a confirmação de "Apagar tag".
fn tag_dialog(view: &LibraryView, tag: &TagId, actions: &LibraryActions) -> Element {
    let actions = *actions;
    let Some(summary) = view.tags.iter().find(|summary| summary.id == *tag) else {
        return rsx! {};
    };
    let on = actions.on;
    let close = move |()| actions.close();
    let id = tag.clone();
    if actions.is_open(&LibraryOverlay::RenameTag(tag.clone())) {
        let on_rename = move |request| {
            actions.close();
            on.rename_tag.call(request);
        };
        let current = summary.name.as_str().to_owned();
        return rsx! { RenameTagDialog { id, current, on_rename, on_close: close } };
    }
    let on_confirm = move |()| {
        actions.close();
        on.delete_tag.call(id.clone());
    };
    rsx! {
        DeleteTagDialog { tag_name: summary.name.as_str().to_owned(), maps: summary.map_count, on_confirm, on_close: close }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routes::library::fixtures::dom_events::{mount, mouse, rerender};
    use crate::routes::library::fixtures::{EventLog, ravenloft_view, screen_dom};
    use crate::state::LibraryPlace;

    const NEW_MAP_BUTTON: &str = "primary-button primary-button--inline";

    fn new_map_dialog_text(view: LibraryView) -> String {
        let mut dom = screen_dom(view, &EventLog::default());
        let listeners = mount(&mut dom);
        mouse(&dom, "click", listeners.with_attr("class", NEW_MAP_BUTTON));
        rerender(&mut dom);
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn new_map_is_created_in_the_open_folder() {
        let html = new_map_dialog_text(ravenloft_view());
        assert!(html.contains("aria-labelledby=\"new-map\""), "{html}");
        assert!(
            html.contains(">Em Campanha de Ravenloft. Grid quadrado"),
            "{html}"
        );
        let mut root = ravenloft_view();
        root.place = LibraryPlace::Folder(None);
        assert!(new_map_dialog_text(root).contains(">Em Biblioteca. Grid quadrado"));
    }

    #[test]
    fn deleting_a_tag_confirms_with_its_map_count_then_asks() {
        let log = EventLog::default();
        let mut view = ravenloft_view();
        view.place = LibraryPlace::Tag(TagId::new("masmorra"));
        let mut dom = screen_dom(view, &log);
        let listeners = mount(&mut dom);
        let delete = listeners.with_attr("class", "text-button text-button--destructive");
        mouse(&dom, "click", delete);
        let dialog = rerender(&mut dom);
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("Apagar a tag “masmorra”?"), "{html}");
        assert!(
            html.contains("Ela sai de 11 mapas; os mapas continuam onde estão."),
            "{html}"
        );
        assert_eq!(log.entries(), Vec::<String>::new());
        mouse(&dom, "click", dialog.with_attr("class", NEW_MAP_BUTTON));
        rerender(&mut dom);
        assert_eq!(
            log.entries(),
            vec![format!("delete_tag {:?}", TagId::new("masmorra"))]
        );
        assert!(!dioxus_ssr::render(&dom).contains("alertdialog"));
    }
}
