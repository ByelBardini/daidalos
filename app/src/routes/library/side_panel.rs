//! O painel da biblioteca: a árvore de pastas (com a raiz "Biblioteca"), as
//! tags e, embaixo, os kits, o "Conectar ao Claude" e a lixeira. O nome fica numa linha, cortado com
//! "…", e o nome inteiro vai no `title`.

mod connect_item;
mod kits_item;

use std::collections::{HashMap, HashSet};

use daidalos_api::folders::FolderSummary;
use daidalos_api::library::{FolderId, TagId};
use daidalos_api::tags::TagSummary;
use daidalos_core::library::FolderName;
use dioxus::prelude::*;

pub(super) use self::connect_item::{ConnectHost, use_connect_link};
use self::connect_item::{ConnectItem, ConnectLink};
pub(super) use self::kits_item::use_kits_link;
use self::kits_item::{KitsItem, KitsLink};
pub(in crate::routes) use self::kits_item::{KitsSidePanel, use_back_to_library};
use super::drag_drop::{DropZone, drop_class};
use super::item_menu::LibraryActions;
use crate::components::{Icon, IconName, PanelSection};
use crate::i18n::use_translator;
use crate::state::{LibraryPlace, LibraryView, LoadState, folder_path};

/// Uma linha da árvore de pastas, já na ordem de leitura.
#[derive(Debug, Clone, PartialEq)]
struct TreeRow {
    /// `None` é a raiz "Biblioteca".
    folder: Option<FolderId>,
    /// `None` na raiz: o nome dela vem do Fluent.
    name: Option<FolderName>,
    depth: u32,
    count: u32,
    has_children: bool,
    expanded: bool,
}

impl TreeRow {
    fn place(&self) -> LibraryPlace {
        LibraryPlace::Folder(self.folder.clone())
    }
}

/// O que o usuário abriu ou fechou na árvore. O caminho até a pasta aberta
/// fica aberto sozinho, até alguém fechá-lo.
#[derive(Debug, Clone, Default, PartialEq)]
struct TreeExpansion {
    opened: HashSet<Option<FolderId>>,
    closed: HashSet<Option<FolderId>>,
}

impl TreeExpansion {
    fn is_expanded(&self, folder: Option<&FolderId>, on_open_path: bool) -> bool {
        let folder = folder.cloned();
        (on_open_path && !self.closed.contains(&folder)) || self.opened.contains(&folder)
    }

    fn set(&mut self, folder: Option<FolderId>, expanded: bool) {
        if expanded {
            self.closed.remove(&folder);
            self.opened.insert(folder);
        } else {
            self.opened.remove(&folder);
            self.closed.insert(folder);
        }
    }
}

/// A raiz e as pastas até a aberta (fora de uma pasta, só a raiz).
fn open_path(view: &LibraryView) -> HashSet<Option<FolderId>> {
    let open = match &view.place {
        LibraryPlace::Folder(folder) => folder.as_ref(),
        _ => None,
    };
    folder_path(view, open)
        .into_iter()
        .filter_map(|crumb| match crumb.place {
            LibraryPlace::Folder(folder) => Some(folder),
            _ => None,
        })
        .collect()
}

fn children_by_parent(
    folders: &[FolderSummary],
) -> HashMap<Option<&FolderId>, Vec<&FolderSummary>> {
    let mut children: HashMap<Option<&FolderId>, Vec<&FolderSummary>> = HashMap::new();
    for summary in folders {
        children
            .entry(summary.parent_id.as_ref())
            .or_default()
            .push(summary);
    }
    children
}

/// As linhas visíveis da árvore em pré-ordem: a raiz e, dentro de cada pasta
/// aberta, as filhas na ordem da biblioteca.
fn tree_rows(view: &LibraryView, expansion: &TreeExpansion) -> Vec<TreeRow> {
    let children = children_by_parent(&view.folders.folders);
    let path = open_path(view);
    let root = TreeRow {
        folder: None,
        name: None,
        depth: 0,
        count: view.folders.root_map_count,
        has_children: children.contains_key(&None),
        expanded: expansion.is_expanded(None, true),
    };
    let mut stack = if root.expanded {
        pending(&children, None, 1)
    } else {
        Vec::new()
    };
    let mut rows = vec![root];
    // Cada pasta entra uma vez só: um ciclo de dado inconsistente não trava.
    let mut seen = HashSet::new();
    while let Some((summary, depth)) = stack.pop() {
        if !seen.insert(&summary.id) {
            continue;
        }
        let folder = Some(summary.id.clone());
        let expanded = expansion.is_expanded(folder.as_ref(), path.contains(&folder));
        if expanded {
            stack.extend(pending(&children, Some(&summary.id), depth + 1));
        }
        rows.push(TreeRow {
            folder,
            name: Some(summary.name.clone()),
            depth,
            count: summary.map_count,
            has_children: children.contains_key(&Some(&summary.id)),
            expanded,
        });
    }
    rows
}

/// As filhas de `parent` para a pilha, de trás para a frente (a primeira sai antes).
fn pending<'a>(
    children: &HashMap<Option<&FolderId>, Vec<&'a FolderSummary>>,
    parent: Option<&FolderId>,
    depth: u32,
) -> Vec<(&'a FolderSummary, u32)> {
    let kids = children.get(&parent).map_or_default(Vec::as_slice);
    kids.iter().rev().map(|kid| (*kid, depth)).collect()
}

/// O que uma tecla faz na árvore.
#[derive(Debug, Clone, PartialEq)]
enum TreeKeyAction {
    Focus(usize),
    Expand(Option<FolderId>),
    Collapse(Option<FolderId>),
    Open(LibraryPlace),
    Ignore,
}

/// ↑/↓ andam, → abre a pasta fechada, ← fecha a aberta, Enter abre o lugar.
fn tree_key_action(key: &Key, rows: &[TreeRow], active: usize) -> TreeKeyAction {
    let Some(row) = rows.get(active) else {
        return TreeKeyAction::Ignore;
    };
    match key {
        Key::ArrowDown => TreeKeyAction::Focus((active + 1).min(rows.len() - 1)),
        Key::ArrowUp => TreeKeyAction::Focus(active.saturating_sub(1)),
        Key::ArrowRight if row.has_children && !row.expanded => {
            TreeKeyAction::Expand(row.folder.clone())
        }
        Key::ArrowLeft if row.has_children && row.expanded => {
            TreeKeyAction::Collapse(row.folder.clone())
        }
        Key::Enter => TreeKeyAction::Open(row.place()),
        _ => TreeKeyAction::Ignore,
    }
}

fn tree_item_id(index: usize) -> String {
    format!("library-tree-item-{index}")
}

/// O painel (`nav.library-side`): pastas, tags e lixeira. Carregando, ele
/// fica `aria-busy`. As pastas da árvore (e a raiz) aceitam o item arrastado.
#[component]
pub(super) fn SidePanel(view: LibraryView, actions: LibraryActions) -> Element {
    let translator = use_translator();
    let on_open = actions.on.open_place;
    let kits = try_use_context::<KitsLink>();
    let kits_open = kits.is_some_and(|link| link.current);
    let connect = try_use_context::<ConnectLink>();
    let busy = view.load == LoadState::Loading;
    let current_tag = match &view.place {
        LibraryPlace::Tag(tag) if !kits_open => Some(tag.clone()),
        _ => None,
    };
    let in_trash = view.place == LibraryPlace::Trash && !kits_open;
    let trash_count = (in_trash && !view.trash.is_empty()).then_some(view.trash.len());
    rsx! {
        nav {
            class: "library-side",
            "aria-label": translator.tr("library-side-label"),
            "aria-busy": busy.then_some("true"),
            FolderTree { view: view.clone(), actions, kits_open }
            TagList { tags: view.tags.clone(), current: current_tag, on_open }
            div { class: "side-trash",
                ul { class: "side-tree",
                    if let Some(link) = kits {
                        KitsItem { link }
                    }
                    if let Some(link) = connect {
                        ConnectItem { link }
                    }
                    PlaceItem {
                        place: LibraryPlace::Trash,
                        icon: IconName::Trash,
                        name: translator.tr("library-side-trash"),
                        count: trash_count.and_then(|count| u32::try_from(count).ok()),
                        current: in_trash,
                        on_open,
                    }
                }
            }
        }
    }
}

/// A árvore (`role="tree"`): o item ativo é o `aria-activedescendant`, e o
/// teclado anda por ele sem mover o foco do DOM.
#[component]
fn FolderTree(view: LibraryView, actions: LibraryActions, kits_open: bool) -> Element {
    let translator = use_translator();
    let on_open = actions.on.open_place;
    let drag = actions.drag.read();
    let mut expansion = use_signal(TreeExpansion::default);
    let mut active = use_signal(|| None::<usize>);
    let rows = tree_rows(&view, &expansion.read());
    let current = match &view.place {
        LibraryPlace::Folder(folder) if !kits_open => Some(folder.clone()),
        _ => None,
    };
    let active_index = active()
        .filter(|index| *index < rows.len())
        .or_else(|| {
            rows.iter()
                .position(|row| Some(&row.folder) == current.as_ref())
        })
        .unwrap_or_default();
    let key_rows = rows.clone();
    rsx! {
        PanelSection { title: translator.tr("library-side-folders"),
            ul {
                class: "side-tree",
                role: "tree",
                tabindex: "0",
                "aria-label": translator.tr("library-side-folders"),
                "aria-activedescendant": tree_item_id(active_index),
                onkeydown: move |event: KeyboardEvent| {
                    let action = tree_key_action(&event.key(), &key_rows, active_index);
                    if action != TreeKeyAction::Ignore {
                        event.prevent_default();
                    }
                    match action {
                        TreeKeyAction::Focus(index) => active.set(Some(index)),
                        TreeKeyAction::Expand(folder) => expansion.write().set(folder, true),
                        TreeKeyAction::Collapse(folder) => expansion.write().set(folder, false),
                        TreeKeyAction::Open(place) => on_open.call(place),
                        TreeKeyAction::Ignore => {}
                    }
                },
                for (index, row) in rows.into_iter().enumerate() {
                    TreeItem {
                        key: "{index}",
                        index,
                        current: current.as_ref() == Some(&row.folder),
                        active: index == active_index,
                        zone: DropZone::of(&drag, &view, row.folder.as_ref()),
                        row,
                        actions,
                        on_toggle: move |(folder, expanded)| expansion.write().set(folder, expanded),
                    }
                }
            }
        }
    }
}

/// Uma pasta da árvore, recuada por `--depth`; a seta abre e fecha.
#[component]
fn TreeItem(
    index: usize,
    row: TreeRow,
    current: bool,
    active: bool,
    zone: DropZone,
    actions: LibraryActions,
    on_toggle: EventHandler<(Option<FolderId>, bool)>,
) -> Element {
    let translator = use_translator();
    let on_open = actions.on.open_place;
    let name = row.name.as_ref().map_or_else(
        || translator.tr("library-crumb-library"),
        |name| name.as_str().to_owned(),
    );
    let icon = if row.folder.is_some() {
        IconName::Folder
    } else {
        IconName::Library
    };
    let twisty = if row.expanded {
        IconName::ChevronDown
    } else {
        IconName::ChevronRight
    };
    let place = row.place();
    let folder = row.folder.clone();
    let (over_target, leave_target, drop_target) =
        (row.folder.clone(), row.folder.clone(), row.folder.clone());
    let expanded = row.expanded;
    rsx! {
        li {
            id: tree_item_id(index),
            class: drop_class("side-item", zone, false),
            role: "treeitem",
            "aria-level": "{row.depth + 1}",
            "aria-expanded": row.has_children.then(|| expanded.to_string()),
            "aria-current": current.then_some("page"),
            "data-active": active.then_some("true"),
            style: "--depth:{row.depth}",
            onclick: move |_| on_open.call(place.clone()),
            ondragover: move |event: DragEvent| {
                if zone.accepts {
                    event.prevent_default();
                    actions.drag_over(over_target.clone());
                }
            },
            ondragleave: move |_| actions.drag_leave(leave_target.as_ref()),
            ondrop: move |event: DragEvent| {
                if zone.accepts {
                    event.prevent_default();
                    actions.drop_on(drop_target.clone());
                }
            },
            span {
                class: "side-item__twisty",
                onclick: move |event: MouseEvent| {
                    event.stop_propagation();
                    on_toggle.call((folder.clone(), !expanded));
                },
                if row.has_children {
                    Icon { name: twisty }
                }
            }
            Icon { name: icon }
            span { class: "side-item__name", title: "{name}", {name.clone()} }
            span { class: "side-item__count", "{row.count}" }
        }
    }
}

/// As tags com a contagem; sem tag, o convite a marcar um mapa.
#[component]
fn TagList(
    tags: Vec<TagSummary>,
    current: Option<TagId>,
    on_open: EventHandler<LibraryPlace>,
) -> Element {
    let translator = use_translator();
    rsx! {
        PanelSection { title: translator.tr("library-side-tags"),
            if tags.is_empty() {
                p { class: "panel-empty", {translator.tr("library-side-tags-empty")} }
            } else {
                ul { class: "side-tree",
                    for tag in tags {
                        PlaceItem {
                            key: "{tag.id.as_str()}",
                            current: current.as_ref() == Some(&tag.id),
                            place: LibraryPlace::Tag(tag.id),
                            icon: IconName::Tag,
                            name: tag.name.as_str().to_owned(),
                            count: Some(tag.map_count),
                            on_open,
                        }
                    }
                }
            }
        }
    }
}

/// Um lugar fora da árvore (tag, lixeira): clique e Enter abrem.
#[component]
fn PlaceItem(
    place: LibraryPlace,
    icon: IconName,
    name: String,
    count: Option<u32>,
    current: bool,
    on_open: EventHandler<LibraryPlace>,
) -> Element {
    let on_key = place.clone();
    rsx! {
        li {
            class: "side-item",
            role: "link",
            tabindex: "0",
            "aria-current": current.then_some("page"),
            onclick: move |_| on_open.call(place.clone()),
            onkeydown: move |event: KeyboardEvent| {
                if event.key() == Key::Enter {
                    on_open.call(on_key.clone());
                }
            },
            Icon { name: icon }
            span { class: "side-item__name", title: "{name}", {name.clone()} }
            if let Some(count) = count {
                span { class: "side-item__count", "{count}" }
            }
        }
    }
}

#[cfg(test)]
mod tests;
