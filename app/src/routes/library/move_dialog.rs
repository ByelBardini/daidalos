//! "Mover para…": a árvore de destinos do `move_targets` (fase 11), com onde o
//! item está e o que a biblioteca recusaria desabilitados. O botão diz o destino.

use daidalos_api::library::FolderId;
use dioxus::prelude::*;

use crate::components::{
    Dialog, Icon, IconName, PrimaryButton, PrimaryButtonKind, SecondaryButton,
};
use crate::i18n::{MessageArg, Translator, use_translator};
use crate::state::{LibraryItem, LibraryView, MoveTarget};

/// Mover um item para uma pasta (`to: None` é a raiz).
///
/// # Examples
///
/// ```
/// use daidalos_api::library::{FolderId, MapId};
/// use daidalos_app::routes::library::MoveRequest;
/// use daidalos_app::state::LibraryItem;
///
/// let request = MoveRequest {
///     item: LibraryItem::Map(MapId::new("taverna")),
///     to: Some(FolderId::new("barovia")),
/// };
/// assert!(request.to.is_some());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveRequest {
    /// O mapa ou a pasta movida.
    pub item: LibraryItem,
    /// O destino; `None` é a raiz.
    pub to: Option<FolderId>,
}

/// O nome do item na vista (o mapa na grade, a pasta na árvore).
pub(super) fn item_name(view: &LibraryView, item: &LibraryItem) -> Option<String> {
    match item {
        LibraryItem::Map(id) => view
            .maps
            .iter()
            .find(|summary| summary.id == *id)
            .map(|summary| summary.name.as_str().to_owned()),
        LibraryItem::Folder(id) => view
            .folders
            .folders
            .iter()
            .find(|summary| summary.id == *id)
            .map(|summary| summary.name.as_str().to_owned()),
    }
}

/// Onde o item mora agora (`None` é a raiz).
pub(super) fn item_location(view: &LibraryView, item: &LibraryItem) -> Option<FolderId> {
    match item {
        LibraryItem::Map(id) => view
            .maps
            .iter()
            .find(|summary| summary.id == *id)
            .and_then(|summary| summary.folder_id.clone()),
        LibraryItem::Folder(id) => view
            .folders
            .folders
            .iter()
            .find(|summary| summary.id == *id)
            .and_then(|summary| summary.parent_id.clone()),
    }
}

fn target_name(translator: &Translator, target: &MoveTarget) -> String {
    target.name.as_ref().map_or_else(
        || translator.tr("library-crumb-library"),
        |name| name.as_str().to_owned(),
    )
}

/// "Mover para Vilarejo de Barovia"; sem escolha, "Mover".
fn submit_label(
    translator: &Translator,
    targets: &[MoveTarget],
    chosen: Option<&Option<FolderId>>,
) -> String {
    let Some(target) =
        chosen.and_then(|folder| targets.iter().find(|target| target.folder == *folder))
    else {
        return translator.tr("library-move-submit-none");
    };
    let place = target_name(translator, target);
    translator.tr_with(
        "library-move-submit",
        &[("place", MessageArg::from(place.as_str()))],
    )
}

/// O diálogo: `here` é onde o item está (rótulo "aqui"); `on_move` recebe o
/// destino escolhido.
#[component]
pub(super) fn MoveDialog(
    item_name: String,
    here: Option<FolderId>,
    targets: Vec<MoveTarget>,
    on_move: EventHandler<Option<FolderId>>,
    on_close: EventHandler<()>,
) -> Element {
    let translator = use_translator();
    let mut chosen = use_signal(|| None::<Option<FolderId>>);
    let label = submit_label(&translator, &targets, chosen.read().as_ref());
    let title = translator.tr_with(
        "library-move-title",
        &[("name", MessageArg::from(item_name.as_str()))],
    );
    rsx! {
        Dialog { title_id: "move-title", title, on_close,
            ul {
                class: "folder-picker",
                role: "tree",
                "aria-label": translator.tr("library-move-tree"),
                for target in targets {
                    MoveTargetRow {
                        key: "{target.folder.as_ref().map_or(\"\", FolderId::as_str)}",
                        here: target.folder == here,
                        selected: chosen.read().as_ref() == Some(&target.folder),
                        target,
                        on_choose: move |folder| chosen.set(Some(folder)),
                    }
                }
            }
            div { class: "dialog__actions",
                SecondaryButton {
                    label: translator.tr("library-cancel"),
                    onclick: move |_| on_close.call(()),
                }
                PrimaryButton {
                    label,
                    kind: PrimaryButtonKind::Button,
                    inline: true,
                    // Sem destino não há o que mover: o botão fica desabilitado.
                    busy: chosen.read().is_none(),
                    onclick: move |_| {
                        if let Some(folder) = chosen() {
                            on_move.call(folder);
                        }
                    },
                }
            }
        }
    }
}

/// Um destino da árvore: clique ou Enter escolhem, se ele aceita o item.
#[component]
fn MoveTargetRow(
    target: MoveTarget,
    here: bool,
    selected: bool,
    on_choose: EventHandler<Option<FolderId>>,
) -> Element {
    let translator = use_translator();
    let name = target_name(&translator, &target);
    let icon = if target.folder.is_some() {
        IconName::Folder
    } else {
        IconName::Library
    };
    let enabled = target.enabled;
    let click_folder = target.folder.clone();
    let key_folder = target.folder.clone();
    rsx! {
        li {
            id: "move-target-{target.folder.as_ref().map_or(\"root\", FolderId::as_str)}",
            class: "side-item",
            role: "treeitem",
            tabindex: if enabled { "0" } else { "-1" },
            style: "--depth:{target.depth}",
            "aria-disabled": (!enabled).then_some("true"),
            "aria-selected": selected.then_some("true"),
            "aria-current": selected.then_some("page"),
            onclick: move |_| {
                if enabled {
                    on_choose.call(click_folder.clone());
                }
            },
            onkeydown: move |event: KeyboardEvent| {
                let chooses = match event.key() {
                    Key::Enter => true,
                    Key::Character(typed) => typed == " ",
                    _ => false,
                };
                if enabled && chooses {
                    event.prevent_default();
                    on_choose.call(key_folder.clone());
                }
            },
            Icon { name: icon }
            span { class: "side-item__name", title: "{name}", {name.clone()} }
            if here {
                span { class: "side-item__count", {translator.tr("library-move-here")} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use daidalos_api::library::MapId;

    use super::*;
    use crate::routes::library::fixtures::dom_events::{mount, mouse, rerender};
    use crate::routes::library::fixtures::{folder, ravenloft_view};
    use crate::state::move_targets;

    #[derive(Clone, Default)]
    struct MoveLog(Rc<RefCell<Vec<Option<FolderId>>>>);

    impl PartialEq for MoveLog {
        fn eq(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.0, &other.0)
        }
    }

    #[component]
    fn MoveUnderTest(item: LibraryItem, log: MoveLog) -> Element {
        let view = ravenloft_view();
        let moved = log.0.clone();
        rsx! {
            MoveDialog {
                item_name: item_name(&view, &item).unwrap_or_default(),
                here: item_location(&view, &item),
                targets: move_targets(&view, &item),
                on_move: move |folder| moved.borrow_mut().push(folder),
                on_close: |()| {},
            }
        }
    }

    fn move_dom(item: LibraryItem, log: &MoveLog) -> VirtualDom {
        let props = MoveUnderTestProps {
            item,
            log: log.clone(),
        };
        let dom = VirtualDom::new_with_props(MoveUnderTest, props);
        dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
        dom
    }

    /// O `li` do destino `name` no HTML.
    fn row<'a>(html: &'a str, name: &str) -> &'a str {
        let title = format!("title=\"{name}\"");
        let found = html.split("<li ").find(|row| row.contains(&title));
        assert!(found.is_some(), "no row for {name}: {html}");
        found.unwrap_or_default()
    }

    #[test]
    fn moving_a_folder_disables_it_and_its_descendants() {
        let mut dom = move_dom(
            LibraryItem::Folder(FolderId::new("ravenloft")),
            &MoveLog::default(),
        );
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("Mover “Campanha de Ravenloft”"), "{html}");
        for name in [
            "Campanha de Ravenloft",
            "Castelo Ravenloft",
            "Vilarejo de Barovia",
            "Biblioteca",
        ] {
            assert!(
                row(&html, name).contains("aria-disabled=\"true\""),
                "{name}: {html}"
            );
        }
        assert!(
            !row(&html, "Encontros avulsos").contains("aria-disabled"),
            "{html}"
        );
        assert!(row(&html, "Biblioteca").contains(">aqui<"), "{html}");
    }

    #[test]
    fn choosing_a_destination_names_it_on_the_button_and_moves_there() {
        let log = MoveLog::default();
        let mut dom = move_dom(
            LibraryItem::Map(MapId::new("Taverna Sangue de Vinha")),
            &log,
        );
        let listeners = mount(&mut dom);
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains(">Mover</button>") && html.contains("disabled"),
            "{html}"
        );
        assert!(
            row(&html, "Campanha de Ravenloft").contains(">aqui<"),
            "{html}"
        );
        mouse(
            &dom,
            "click",
            listeners.with_attr("id", "move-target-barovia"),
        );
        rerender(&mut dom);
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains(">Mover para Vilarejo de Barovia</button>"),
            "{html}"
        );
        let button = listeners.with_attr("class", "primary-button primary-button--inline");
        mouse(&dom, "click", button);
        assert_eq!(*log.0.borrow(), vec![Some(FolderId::new("barovia"))]);
    }

    #[test]
    fn the_root_is_called_library_on_the_button() {
        let translator = Translator::pt_br().expect("pt-BR loads");
        let root = MoveTarget {
            folder: None,
            name: None,
            depth: 0,
            enabled: true,
        };
        assert_eq!(
            submit_label(&translator, &[root], Some(&None)),
            "Mover para Biblioteca"
        );
    }

    #[test]
    fn location_and_name_come_from_the_view() {
        let mut view = ravenloft_view();
        view.folders
            .folders
            .push(folder("cripta", Some("castelo"), "Cripta", 0));
        let item = LibraryItem::Folder(FolderId::new("cripta"));
        assert_eq!(item_location(&view, &item), Some(FolderId::new("castelo")));
        assert_eq!(item_name(&view, &item).as_deref(), Some("Cripta"));
    }
}
