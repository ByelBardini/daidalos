//! As confirmações da biblioteca: mandar uma **pasta** à lixeira (com o que vai
//! junto) e apagar uma tag. Mapa vai à lixeira sem confirmar: a lixeira desfaz.

use std::collections::HashSet;

use daidalos_api::folders::FolderSummary;
use daidalos_api::library::FolderId;
use dioxus::prelude::*;

use crate::components::{Dialog, PrimaryButton, PrimaryButtonKind, SecondaryButton};
use crate::i18n::{MessageArg, use_translator};

/// O que vai junto com a pasta: os mapas dela e das descendentes, e quantas
/// descendentes. Cada pasta conta uma vez (dado com ciclo não trava).
pub(super) fn folder_contents(folders: &[FolderSummary], folder: &FolderId) -> (u32, u32) {
    let mut seen: HashSet<&FolderId> = HashSet::from([folder]);
    let mut pending = vec![folder];
    let mut maps = 0_u32;
    while let Some(current) = pending.pop() {
        if let Some(summary) = folders.iter().find(|summary| summary.id == *current) {
            maps = maps.saturating_add(summary.map_count);
        }
        let children = folders
            .iter()
            .filter(|summary| summary.parent_id.as_ref() == Some(current));
        pending.extend(children.filter_map(|child| seen.insert(&child.id).then_some(&child.id)));
    }
    let descendants = u32::try_from(seen.len().saturating_sub(1)).unwrap_or(u32::MAX);
    (maps, descendants)
}

/// A confirmação de uma ação sem campo (`alertdialog`, foco no Cancelar).
/// `destructive` pinta o botão quando a ação não tem volta (a lixeira).
#[component]
pub(super) fn ConfirmDialog(
    title_id: String,
    title: String,
    text: String,
    confirm_label: String,
    on_confirm: EventHandler<()>,
    on_close: EventHandler<()>,
    #[props(default)] destructive: bool,
) -> Element {
    let translator = use_translator();
    rsx! {
        Dialog { title_id, title, description: text, alert: true, on_close,
            div { class: "dialog__actions",
                SecondaryButton {
                    label: translator.tr("library-cancel"),
                    onclick: move |_| on_close.call(()),
                }
                PrimaryButton {
                    label: confirm_label,
                    kind: PrimaryButtonKind::Button,
                    inline: true,
                    destructive,
                    onclick: move |_| on_confirm.call(()),
                }
            }
        }
    }
}

/// "Mover “Castelo Ravenloft” para a lixeira?" com o que vai junto.
#[component]
pub(super) fn TrashConfirmDialog(
    folder_name: String,
    maps: u32,
    folders: u32,
    on_confirm: EventHandler<()>,
    on_close: EventHandler<()>,
) -> Element {
    let translator = use_translator();
    let name = [("name", MessageArg::from(folder_name.as_str()))];
    let text = if maps == 0 && folders == 0 {
        translator.tr("library-trash-folder-empty")
    } else {
        let counts = [
            ("maps", MessageArg::from(maps)),
            ("folders", MessageArg::from(folders)),
        ];
        translator.tr_with("library-trash-folder-text", &counts)
    };
    rsx! {
        ConfirmDialog {
            title_id: "trash-folder-title",
            title: translator.tr_with("library-trash-folder-title", &name),
            text,
            confirm_label: translator.tr("library-trash-folder-submit"),
            on_confirm,
            on_close,
        }
    }
}

/// "Apagar a tag “masmorra”?": a tag sai dos mapas, os mapas ficam.
#[component]
pub(super) fn DeleteTagDialog(
    tag_name: String,
    maps: u32,
    on_confirm: EventHandler<()>,
    on_close: EventHandler<()>,
) -> Element {
    let translator = use_translator();
    let name = [("name", MessageArg::from(tag_name.as_str()))];
    rsx! {
        ConfirmDialog {
            title_id: "delete-tag-title",
            title: translator.tr_with("library-delete-tag-title", &name),
            text: translator.tr_with("library-delete-tag-text", &[("count", MessageArg::from(maps))]),
            confirm_label: translator.tr("library-delete-tag"),
            on_confirm,
            on_close,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Translator;
    use crate::routes::library::fixtures::{folder, ravenloft_view};

    #[component]
    fn CastleTrash(maps: u32, folders: u32) -> Element {
        rsx! {
            TrashConfirmDialog {
                folder_name: "Castelo Ravenloft",
                maps,
                folders,
                on_confirm: |()| {},
                on_close: |()| {},
            }
        }
    }

    fn render_castle(maps: u32, folders: u32) -> String {
        let mut dom = VirtualDom::new_with_props(CastleTrash, CastleTrashProps { maps, folders });
        dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_confirmation_counts_what_goes_along() {
        let html = render_castle(7, 1);
        assert!(html.contains("role=\"alertdialog\""), "{html}");
        assert!(
            html.contains("Mover “Castelo Ravenloft” para a lixeira?"),
            "{html}"
        );
        assert!(
            html.contains(
                "Vão junto 7 mapas e 1 pasta. Tudo volta junto se você restaurar a pasta; depois de 30 dias na lixeira, some de vez."
            ),
            "{html}"
        );
        assert!(html.contains(">Mover para a lixeira</button>"), "{html}");
    }

    #[test]
    fn an_empty_folder_says_so() {
        let html = render_castle(0, 0);
        assert!(html.contains("A pasta está vazia."), "{html}");
    }

    #[test]
    fn contents_add_the_maps_of_every_descendant() {
        let mut view = ravenloft_view();
        view.folders
            .folders
            .push(folder("cripta", Some("castelo"), "Cripta", 3));
        view.folders
            .folders
            .push(folder("tumba", Some("cripta"), "Tumba", 1));
        let castle = FolderId::new("castelo");
        assert_eq!(folder_contents(&view.folders.folders, &castle), (11, 2));
        let ravenloft = FolderId::new("ravenloft");
        assert_eq!(folder_contents(&view.folders.folders, &ravenloft), (20, 4));
    }

    #[test]
    fn a_cycle_in_the_data_counts_each_folder_once() {
        let folders = vec![
            folder("a", Some("b"), "A", 1),
            folder("b", Some("a"), "B", 2),
        ];
        assert_eq!(folder_contents(&folders, &FolderId::new("a")), (3, 1));
    }
}
