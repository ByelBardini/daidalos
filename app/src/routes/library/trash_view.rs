//! A vista da lixeira: o que foi apagado, com a origem e o prazo, e as ações
//! de restaurar, apagar de vez e esvaziar. Apagar de vez e esvaziar pedem uma
//! confirmação que diz que não tem volta; restaurar vai direto.

use daidalos_api::library::MapId;
use daidalos_api::trash::{TrashContents, TrashItem, TrashKind};
use dioxus::prelude::*;

use super::LibraryHead;
use super::LibraryUpdateNotice;
use super::library_states::NoticeMessage;
use super::map_thumbnail::MapThumbnail;
use super::trash_confirm_dialog::ConfirmDialog;
use crate::components::{Icon, IconName, SecondaryButton, SecondaryButtonSize, TextButton};
use crate::i18n::relative_time::{LocalNow, format_deleted, format_purge_in};
use crate::i18n::{MessageArg, Translator, use_translator};
use crate::state::{LibraryNotice, ThumbnailDriver};

/// O que espera a confirmação de não ter volta.
#[derive(Debug, Clone, PartialEq)]
enum PendingPurge {
    Item(TrashItem),
    All,
}

/// A lixeira inteira: cabeçalho, aviso, as linhas (ou a lixeira vazia) e a
/// confirmação aberta. `on_purge` e `on_empty` só saem do diálogo.
#[component]
pub(super) fn TrashView(
    items: Vec<TrashItem>,
    now: LocalNow,
    notice: Option<LibraryNotice>,
    on_restore: EventHandler<TrashItem>,
    on_purge: EventHandler<TrashItem>,
    on_empty: EventHandler<()>,
) -> Element {
    let translator = use_translator();
    let mut pending = use_signal(|| None::<PendingPurge>);
    let totals = trash_totals(&items);
    rsx! {
        LibraryHead {
            title: translator.tr("library-title-trash"),
            meta: translator.tr("library-trash-meta"),
            actions: empty_action(&translator, !items.is_empty(), pending),
        }
        LibraryUpdateNotice {}
        if let Some(notice) = notice {
            NoticeMessage { notice }
        }
        TrashRows { items, now, on_restore, on_purge: move |item| pending.set(Some(PendingPurge::Item(item))) }
        if let Some(purge) = pending() {
            PurgeDialog { purge, totals, on_purge, on_empty, pending }
        }
    }
}

/// "Esvaziar lixeira", que só existe quando há o que esvaziar.
fn empty_action(
    translator: &Translator,
    has_items: bool,
    mut pending: Signal<Option<PendingPurge>>,
) -> Option<Element> {
    has_items.then(|| {
        rsx! {
            SecondaryButton {
                label: translator.tr("library-trash-empty-action"),
                onclick: move |_| pending.set(Some(PendingPurge::All)),
            }
        }
    })
}

/// As linhas, o mais recente primeiro (a ordem da biblioteca), ou a lixeira vazia.
#[component]
fn TrashRows(
    items: Vec<TrashItem>,
    now: LocalNow,
    on_restore: EventHandler<TrashItem>,
    on_purge: EventHandler<TrashItem>,
) -> Element {
    let translator = use_translator();
    if items.is_empty() {
        return rsx! {
            div { class: "library-state",
                p { class: "library-state__text", {translator.tr("library-trash-empty-state")} }
            }
        };
    }
    rsx! {
        ul { class: "trash-list",
            for item in items {
                TrashRow { key: "{item.kind.as_str()}-{item.id}", item, now, on_restore, on_purge }
            }
        }
    }
}

/// Uma linha: miniatura ou pasta, nome, a linha de detalhe e as duas ações.
#[component]
fn TrashRow(
    item: TrashItem,
    now: LocalNow,
    on_restore: EventHandler<TrashItem>,
    on_purge: EventHandler<TrashItem>,
) -> Element {
    let translator = use_translator();
    let detail = row_detail(&translator, &item, now);
    let image = use_hook(|| last_picture(&item));
    let restored = item.clone();
    let purged = item.clone();
    rsx! {
        li { class: "trash-row",
            div { class: "trash-row__thumb", {row_thumb(&item, image)} }
            div {
                div { class: "trash-row__name", title: "{item.name}", {item.name.clone()} }
                div { class: "trash-row__meta", {detail} }
            }
            div { class: "trash-row__actions",
                SecondaryButton {
                    label: translator.tr("library-trash-restore"),
                    icon: IconName::Restore,
                    size: SecondaryButtonSize::Small,
                    onclick: move |_| on_restore.call(restored.clone()),
                }
                TextButton {
                    label: translator.tr("library-trash-purge"),
                    destructive: true,
                    onclick: move |_| on_purge.call(purged.clone()),
                }
            }
        }
    }
}

/// A última miniatura guardada do mapa: a lixeira só lê, nunca gera.
fn last_picture(item: &TrashItem) -> Option<String> {
    let driver = try_consume_context::<ThumbnailDriver>()?;
    let id = (item.kind == TrashKind::Map).then(|| MapId::new(item.id.as_str()))?;
    driver.cached(&id)
}

/// A miniatura do mapa (a guardada ou o `preview`); pasta (ou mapa sem
/// `preview`) é ícone.
fn row_thumb(item: &TrashItem, image: Option<String>) -> Element {
    match (item.kind, &item.preview) {
        (TrashKind::Map, Some(preview)) => rsx! {
            MapThumbnail { preview: *preview, id: MapId::new(item.id.as_str()), image, fill_box: true }
        },
        (TrashKind::Map, None) => rsx! { Icon { name: IconName::Library } },
        (TrashKind::Folder, _) => rsx! { Icon { name: IconName::Folder } },
    }
}

/// "de Encontros avulsos · apagado há 12 dias · some em 18 dias"; a pasta
/// começa pelo que leva junto. Sem origem, o item saiu da raiz ("Biblioteca").
fn row_detail(translator: &Translator, item: &TrashItem, now: LocalNow) -> String {
    let origin = item
        .origin
        .clone()
        .unwrap_or_else(|| translator.tr("library-title-root"));
    let mut args = vec![
        ("origin", MessageArg::from(origin)),
        (
            "deleted",
            MessageArg::from(format_deleted(translator, item.kind, item.deleted_at, now)),
        ),
        (
            "purge",
            MessageArg::from(format_purge_in(translator, item.purge_at, now.at)),
        ),
    ];
    if item.kind == TrashKind::Map {
        return translator.tr_with("library-trash-map-detail", &args);
    }
    let contents = item.contents.unwrap_or(TrashContents {
        maps: 0,
        folders: 0,
    });
    let counts = [
        ("maps", MessageArg::from(contents.maps)),
        ("folders", MessageArg::from(contents.folders)),
    ];
    let text = translator.tr_with("library-trash-folder-contents", &counts);
    args.push(("contents", MessageArg::from(text)));
    translator.tr_with("library-trash-folder-detail", &args)
}

/// Tudo o que esvaziar apaga: cada mapa e cada pasta, os de dentro inclusos.
fn trash_totals(items: &[TrashItem]) -> TrashContents {
    items.iter().fold(
        TrashContents {
            maps: 0,
            folders: 0,
        },
        |total, item| {
            let inside = item.contents.unwrap_or(TrashContents {
                maps: 0,
                folders: 0,
            });
            let (maps, folders) = match item.kind {
                TrashKind::Map => (1, 0),
                TrashKind::Folder => (inside.maps, inside.folders.saturating_add(1)),
            };
            TrashContents {
                maps: total.maps.saturating_add(maps),
                folders: total.folders.saturating_add(folders),
            }
        },
    )
}

/// "Apagar “x” de vez?" ou "Esvaziar a lixeira?", com o botão destrutivo.
#[component]
fn PurgeDialog(
    purge: PendingPurge,
    totals: TrashContents,
    on_purge: EventHandler<TrashItem>,
    on_empty: EventHandler<()>,
    mut pending: Signal<Option<PendingPurge>>,
) -> Element {
    let translator = use_translator();
    let (title_id, title, text) = purge_texts(&translator, &purge, totals);
    rsx! {
        ConfirmDialog {
            title_id,
            title,
            text,
            confirm_label: translator.tr("library-trash-purge"),
            destructive: true,
            on_confirm: move |()| {
                pending.set(None);
                match &purge {
                    PendingPurge::Item(item) => on_purge.call(item.clone()),
                    PendingPurge::All => on_empty.call(()),
                }
            },
            on_close: move |()| pending.set(None),
        }
    }
}

/// O id do título, o título e o texto de cada confirmação.
fn purge_texts(
    translator: &Translator,
    purge: &PendingPurge,
    totals: TrashContents,
) -> (&'static str, String, String) {
    let counts = |contents: TrashContents| {
        [
            ("maps", MessageArg::from(contents.maps)),
            ("folders", MessageArg::from(contents.folders)),
        ]
    };
    let PendingPurge::Item(item) = purge else {
        let title = translator.tr("library-empty-trash-title");
        let text = translator.tr_with("library-empty-trash-text", &counts(totals));
        return ("empty-trash-title", title, text);
    };
    let title = translator.tr_with(
        "library-purge-title",
        &[("name", MessageArg::from(item.name.as_str()))],
    );
    let text = match (item.kind, item.contents) {
        (TrashKind::Folder, Some(contents)) => {
            translator.tr_with("library-purge-folder-text", &counts(contents))
        }
        _ => translator.tr("library-purge-text"),
    };
    ("purge-title", title, text)
}

#[cfg(test)]
mod tests;
