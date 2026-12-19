//! Tags no painel Objetos (telas `#tags-*`): a busca por nome ou tag, os atalhos
//! das tags em uso, o menu "Tags…" de cada bloco e a gravação pelo diálogo.

use std::sync::Arc;

use daidalos_core::document::ObjectRef;
use daidalos_core::library::TagName;
use dioxus::prelude::*;

use super::catalog::{UploadTile, matches_search, pack_ref};
use crate::components::{
    ActionMenu, ActionMenuItem, FormMessage, FormMessageTone, Icon, IconName, TagChoice, TagsDialog,
};
use crate::i18n::{MessageArg, use_translator};
use crate::services::{AssetTagStore, AssetTags, Kit, ObjectPack, TagCount};

/// As tags lidas do disco, para o painel inteiro. Só existe o que fazer com
/// elas quando há o store no contexto.
#[derive(Clone)]
pub(super) struct TagBoard {
    store: Option<Arc<dyn AssetTagStore>>,
    /// `None` sem store ou com o índice ilegível.
    tags: Signal<Option<AssetTags>>,
    not_saved: Signal<bool>,
    editing: Signal<Option<Tagging>>,
}

/// O objeto cujo diálogo está aberto.
#[derive(Debug, Clone, PartialEq)]
struct Tagging {
    asset: ObjectRef,
    name: String,
}

fn read_tags(store: &dyn AssetTagStore) -> Option<AssetTags> {
    let read = store.all();
    read.inspect_err(|error| tracing::warn!(%error, "asset tags could not be read"))
        .ok()
}

/// Lê o store do contexto e oferece o quadro aos blocos do painel.
pub(super) fn use_tag_board() -> TagBoard {
    let store = use_hook(try_consume_context::<Arc<dyn AssetTagStore>>);
    let reader = store.clone();
    let tags = use_signal(move || reader.as_deref().and_then(read_tags));
    let not_saved = use_signal(|| false);
    let editing = use_signal(|| None);
    use_context_provider(|| TagBoard {
        store,
        tags,
        not_saved,
        editing,
    })
}

impl TagBoard {
    /// Se há o store no contexto.
    pub(super) fn hosted(&self) -> bool {
        self.store.is_some()
    }

    fn editable(&self) -> bool {
        self.tags.read().is_some()
    }

    /// Com o que a busca casa neste desenho.
    pub(super) fn search(&self, kits: &[Kit]) -> TagSearch {
        let tags = self.tags.read().clone();
        let kits = if tags.is_some() {
            kits.to_vec()
        } else {
            Vec::new()
        };
        TagSearch {
            tags: tags.unwrap_or_default(),
            kits,
        }
    }

    fn save(&self, asset: &ObjectRef, chosen: Vec<TagName>) {
        let Some(store) = self.store.as_deref() else {
            return;
        };
        let written = store.set(asset, chosen);
        if let Err(error) = &written {
            tracing::warn!(%error, "asset tags could not be saved");
        }
        let (mut tags, mut not_saved) = (self.tags, self.not_saved);
        not_saved.set(written.is_err());
        tags.set(read_tags(store));
    }
}

/// As tags que valem para a busca; vazio quando não há o que ler.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct TagSearch {
    tags: AssetTags,
    kits: Vec<Kit>,
}

impl TagSearch {
    fn of<'a>(&'a self, asset: &ObjectRef) -> &'a [TagName] {
        self.tags.effective(asset, &self.kits)
    }

    /// Nome **ou** tag, sem acento nem caixa.
    pub(super) fn matches(&self, asset: Option<&ObjectRef>, name: &str, query: &str) -> bool {
        let tags = asset.map_or(&[][..], |asset| self.of(asset));
        matches_search(name, query) || tags.iter().any(|tag| matches_search(tag.as_str(), query))
    }

    /// As tags em uso no set, nos importados e nos kits.
    fn in_use(&self, uploads: &[UploadTile]) -> Vec<TagCount> {
        let pack = ObjectPack::all().iter().filter_map(pack_ref);
        let mine = uploads.iter().map(|tile| ObjectRef::Upload {
            hash: tile.object.hash.clone(),
        });
        self.tags.in_use(pack.chain(mine), &self.kits)
    }
}

/// O aviso do índice ilegível ou da gravação recusada.
#[component]
pub(super) fn TagsNotice() -> Element {
    let translator = use_translator();
    let Some(board) = try_use_context::<TagBoard>() else {
        return rsx! {};
    };
    let key = match (board.hosted(), board.editable(), (board.not_saved)()) {
        (false, ..) | (true, true, false) => return rsx! {},
        (true, false, _) => "object-tags-unreadable",
        (true, true, true) => "object-tags-not-saved",
    };
    rsx! { FormMessage { tone: FormMessageTone::Error, text: translator.tr(key) } }
}

/// Os atalhos das tags em uso: o clique põe a tag na busca, o segundo limpa.
#[component]
pub(super) fn TagChips(
    search: TagSearch,
    uploads: Vec<UploadTile>,
    query: Signal<String>,
) -> Element {
    let translator = use_translator();
    let mut query = query;
    let used = search.in_use(&uploads);
    if used.is_empty() {
        return rsx! {};
    }
    let typed = TagName::new(&query()).ok().map(|name| name.folded());
    let chip = |tag: TagCount| {
        let pressed = typed == Some(tag.name.folded());
        (tag.name.as_str().to_owned(), pressed)
    };
    rsx! {
        div { class: "tag-chips", role: "group", aria_label: translator.tr("object-tags-group"),
            for (name, pressed) in used.into_iter().map(chip) {
                button {
                    key: "{name}",
                    class: "tag-chip",
                    r#type: "button",
                    "data-tag": "{name}",
                    aria_pressed: pressed.to_string(),
                    onclick: {
                        let name = name.clone();
                        move |_| query.set(if pressed { String::new() } else { name.clone() })
                    },
                    "{name}"
                }
            }
        }
    }
}

/// O bloco com o "…" e o botão direito. Sem tags legíveis, só o bloco.
#[component]
pub(super) fn TagCell(name: String, asset: ObjectRef, children: Element) -> Element {
    let translator = use_translator();
    let mut open = use_signal(|| false);
    let board = try_use_context::<TagBoard>().filter(TagBoard::editable);
    let Some(board) = board else {
        return rsx! { {children} };
    };
    let label = translator.tr_with(
        "object-tags-actions",
        &[("name", MessageArg::from(name.as_str()))],
    );
    let target = Tagging {
        asset,
        name: name.clone(),
    };
    rsx! {
        div {
            class: "object-cell",
            "data-cell": "{name}",
            oncontextmenu: move |event: MouseEvent| {
                event.prevent_default();
                open.set(true);
            },
            {children}
            // As teclas no "…" e no menu não são atalhos do editor.
            div { onkeydown: |event: KeyboardEvent| event.stop_propagation(),
                button {
                    class: "object-cell__more",
                    r#type: "button",
                    aria_label: "{label}",
                    aria_haspopup: "menu",
                    aria_expanded: open().to_string(),
                    onclick: move |_| open.set(true),
                    Icon { name: IconName::MoreHorizontal }
                }
                if open() {
                    TagMenu {
                        label: label.clone(),
                        on_pick: move |()| {
                            open.set(false);
                            let mut editing = board.editing;
                            editing.set(Some(target.clone()));
                        },
                        on_close: move |()| open.set(false),
                    }
                }
            }
        }
    }
}

#[component]
fn TagMenu(label: String, on_pick: EventHandler<()>, on_close: EventHandler<()>) -> Element {
    let translator = use_translator();
    let tags = ActionMenuItem {
        label: translator.tr("object-tags-menu"),
        shortcut: None,
        destructive: false,
        on_select: on_pick,
    };
    rsx! {
        div { class: "menu-dismiss", onclick: move |_| on_close.call(()) }
        ActionMenu { label, items: vec![tags], on_close }
    }
}

/// O diálogo do objeto escolhido no menu.
#[component]
pub(super) fn TagEditor(search: TagSearch, uploads: Vec<UploadTile>) -> Element {
    let translator = use_translator();
    let Some(board) = try_use_context::<TagBoard>() else {
        return rsx! {};
    };
    let mut editing = board.editing;
    let Some(Tagging { asset, name }) = editing() else {
        return rsx! {};
    };
    let choice = |tag: TagCount| TagChoice {
        name: tag.name,
        count: u32::try_from(tag.objects).unwrap_or(u32::MAX),
    };
    let title = translator.tr_with(
        "object-tags-title",
        &[("name", MessageArg::from(name.as_str()))],
    );
    let marked = search.of(&asset).to_vec();
    rsx! {
        // As teclas apertadas no diálogo não são atalhos do editor.
        div { onkeydown: |event: KeyboardEvent| event.stop_propagation(),
            TagsDialog {
                title,
                tags: search.in_use(&uploads).into_iter().map(choice).collect::<Vec<_>>(),
                marked,
                count_key: "object-tags-count",
                on_save: move |chosen| {
                    board.save(&asset, chosen);
                    editing.set(None);
                },
                on_close: move |()| editing.set(None),
            }
        }
    }
}

#[cfg(test)]
mod tests;
