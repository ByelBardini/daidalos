//! A tela da biblioteca: a barra com o caminho, o painel de pastas e tags e a
//! área do lugar aberto (cabeçalho, busca e ordem, subpastas e grade, ou a
//! lixeira). Guiada
//! só pela [`LibraryView`]: os eventos sobem para quem monta a tela. O menu,
//! o renomear no lugar, os diálogos e o arraste são estado local da tela. O
//! aviso de atualização vem do contexto do [`UpdateHost`]; a faixa da
//! exportação ([`ExportStrip`]), do `ExportHost`.

mod area_menu;
pub mod connect_clients;
mod connect_dialog;
mod drag_drop;
mod item_menu;
mod library_bar;
mod library_dialogs;
mod library_route;
mod library_states;
mod map_grid;
mod map_thumbnail;
mod move_dialog;
mod new_item_dialog;
mod rename_field;
mod side_panel;
mod tags_dialog;
mod trash_confirm_dialog;
mod trash_view;
mod update_host;
mod update_notice;

use daidalos_api::library::{MapId, TagId, UnixMillis};
use daidalos_api::maps::MapSort;
use daidalos_api::trash::TrashItem;
use dioxus::prelude::*;

use self::area_menu::{AreaMenu, area_creates, open_area_menu};
use self::item_menu::{LibraryActions, LibraryOverlay, use_library_actions};
use self::library_bar::LibraryBar;
use self::library_dialogs::LibraryDialogs;
pub use self::library_route::LibraryRoute;
use self::library_states::{EmptyLibrary, LibraryLoading, LoadFailed, NoticeMessage, SearchEmpty};
use self::map_grid::{LibraryGrid, map_tiles};
pub use self::map_thumbnail::{MapThumbnail, MapThumbnailProps, thumbnail_stroke_width};
pub use self::move_dialog::MoveRequest;
use self::new_item_dialog::NewItemKind;
pub use self::new_item_dialog::{NewItemName, NewItemRequest, RenameTagRequest};
pub use self::rename_field::RenameRequest;
use self::side_panel::SidePanel;
pub(super) use self::side_panel::{KitsSidePanel, use_back_to_library};
pub use self::tags_dialog::SetTagsRequest;
use self::trash_view::TrashView;
pub use self::update_host::{UpdateActions, UpdateHost};
use self::update_notice::LibraryUpdateNotice;
use crate::components::{
    ExportStrip, IconName, PrimaryButton, PrimaryButtonKind, SearchField, SecondaryButton,
    TextButton,
};
use crate::i18n::relative_time::{LocalNow, UtcOffset};
use crate::i18n::{MessageArg, Translator, use_translator};
use crate::state::{LibraryItem, LibraryPlace, LibraryView, LoadState, breadcrumb, subfolders};

/// As ordens do seletor, na ordem em que aparecem.
const SORTS: [MapSort; 3] = [MapSort::Edited, MapSort::Name, MapSort::Created];

/// O que a tela pede a quem a monta: navegar, ler de novo e as ações já
/// validadas (cada uma vira uma chamada do `LibraryDriver`).
#[derive(Clone, Copy, PartialEq)]
pub struct LibraryEvents {
    /// Abrir um lugar (caminho, painel, subpasta).
    pub open_place: EventHandler<LibraryPlace>,
    /// O texto da busca mudou.
    pub search: EventHandler<String>,
    /// Outra ordem dos mapas.
    pub sort: EventHandler<MapSort>,
    /// Abrir um mapa no editor (duplo clique ou Enter).
    pub open_map: EventHandler<MapId>,
    /// Criar mapa ou pasta na pasta aberta ("Criar e abrir", "Criar pasta").
    pub create: EventHandler<NewItemRequest>,
    /// Renomear no lugar (Enter no campo).
    pub rename: EventHandler<RenameRequest>,
    /// Mover pelo diálogo ou soltando sobre uma pasta.
    pub move_item: EventHandler<MoveRequest>,
    /// "Duplicar como modelo".
    pub duplicate_map: EventHandler<MapId>,
    /// Mandar à lixeira: o mapa direto, a pasta depois de confirmar.
    pub trash_item: EventHandler<LibraryItem>,
    /// "Salvar tags" no diálogo das tags.
    pub set_tags: EventHandler<SetTagsRequest>,
    /// "Renomear tag" na vista da tag.
    pub rename_tag: EventHandler<RenameTagRequest>,
    /// "Apagar tag" confirmado.
    pub delete_tag: EventHandler<TagId>,
    /// "Restaurar" na lixeira (o item leva nome e origem para o aviso).
    pub restore: EventHandler<TrashItem>,
    /// "Apagar de vez" confirmado.
    pub purge: EventHandler<TrashItem>,
    /// "Esvaziar lixeira" confirmado.
    pub empty_trash: EventHandler<()>,
    /// "Tentar de novo" depois de uma leitura que falhou.
    pub retry: EventHandler<()>,
}

/// A biblioteca inteira (`div.library-frame`). `now` e `offset` dizem a data
/// relativa e a data completa de cada mapa.
///
/// # Examples
///
/// ```
/// use daidalos_api::library::UnixMillis;
/// use daidalos_app::i18n::Translator;
/// use daidalos_app::routes::library::{LibraryEvents, LibraryScreen};
/// use daidalos_app::state::LibraryView;
/// use dioxus::prelude::*;
///
/// fn library() -> Element {
///     let ignore = EventHandler::new(|()| {});
///     let on = LibraryEvents {
///         open_place: EventHandler::new(|_| {}),
///         search: EventHandler::new(|_| {}),
///         sort: EventHandler::new(|_| {}),
///         open_map: EventHandler::new(|_| {}),
///         create: EventHandler::new(|_| {}),
///         rename: EventHandler::new(|_| {}),
///         move_item: EventHandler::new(|_| {}),
///         duplicate_map: EventHandler::new(|_| {}),
///         trash_item: EventHandler::new(|_| {}),
///         set_tags: EventHandler::new(|_| {}),
///         rename_tag: EventHandler::new(|_| {}),
///         delete_tag: EventHandler::new(|_| {}),
///         restore: EventHandler::new(|_| {}),
///         purge: EventHandler::new(|_| {}),
///         empty_trash: ignore,
///         retry: ignore,
///     };
///     let view = LibraryView::default();
///     rsx! { LibraryScreen { view, now: UnixMillis::new(0), on } }
/// }
/// # let mut dom = VirtualDom::new(library);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Abrindo a biblioteca…"));
/// ```
#[component]
pub fn LibraryScreen(
    view: LibraryView,
    now: UnixMillis,
    on: LibraryEvents,
    #[props(default)] offset: UtcOffset,
) -> Element {
    let busy = view.load == LoadState::Loading;
    let local_now = LocalNow { at: now, offset };
    let actions = use_library_actions(&on);
    let creates = area_creates(&view);
    rsx! {
        div { class: "library-frame",
            LibraryBar { crumbs: breadcrumb(&view), on_open: on.open_place }
            SidePanel { view: view.clone(), actions }
            main {
                class: "library-main",
                "aria-busy": busy.then_some("true"),
                oncontextmenu: move |event: MouseEvent| open_area_menu(&actions, creates, &event),
                LibraryArea { view: view.clone(), now: local_now, actions }
                if actions.is_open(&LibraryOverlay::AreaMenu) {
                    AreaMenu { actions }
                }
            }
            ExportStrip {}
            LibraryDialogs { view, actions }
        }
    }
}

/// A área conforme a leitura: esqueleto, erro ou o lugar pronto.
#[component]
fn LibraryArea(view: LibraryView, now: LocalNow, actions: LibraryActions) -> Element {
    let translator = use_translator();
    let title = area_title(&translator, &view);
    match view.load {
        LoadState::Loading => rsx! { LibraryLoading { title } },
        LoadState::Failed(_) => rsx! {
            LibraryHead { title, meta: String::new() }
            LoadFailed { on_retry: actions.on.retry }
        },
        LoadState::Ready => rsx! { ReadyArea { view, now, actions } },
    }
}

/// O lugar pronto: cabeçalho, aviso, busca e ordem, e o conteúdo do lugar.
#[component]
fn ReadyArea(view: LibraryView, now: LocalNow, actions: LibraryActions) -> Element {
    if matches!(view.place, LibraryPlace::Trash) {
        let on = actions.on;
        return rsx! {
            TrashView {
                items: view.trash,
                now,
                notice: view.notice,
                on_restore: on.restore,
                on_purge: on.purge,
                on_empty: on.empty_trash,
            }
        };
    }
    let translator = use_translator();
    let title = area_title(&translator, &view);
    let meta = area_meta(&translator, &view);
    let notice = view.notice.clone();
    let folders: Vec<_> = subfolders(&view).into_iter().cloned().collect();
    let first_use = matches!(view.place, LibraryPlace::Folder(None))
        && view.maps.is_empty()
        && folders.is_empty();
    if first_use {
        return rsx! {
            LibraryHead { title, meta }
            LibraryUpdateNotice {}
            if let Some(notice) = notice {
                NoticeMessage { notice }
            }
            EmptyLibrary {
                on_new_map: move |()| actions.open(LibraryOverlay::NewItem(NewItemKind::Map)),
                on_new_folder: move |()| actions.open(LibraryOverlay::NewItem(NewItemKind::Folder)),
            }
        };
    }
    rsx! {
        LibraryHead { title, meta, actions: head_actions(&translator, &view.place, &actions) }
        LibraryUpdateNotice {}
        if let Some(notice) = notice {
            NoticeMessage { notice }
        }
        LibraryTools { place: view.place.clone(), sort: view.sort, on: actions.on }
        PlaceContent { view, folders, now, actions }
    }
}

/// O que o lugar mostra abaixo das ferramentas.
#[component]
fn PlaceContent(
    view: LibraryView,
    folders: Vec<daidalos_api::folders::FolderSummary>,
    now: LocalNow,
    actions: LibraryActions,
) -> Element {
    let translator = use_translator();
    let on = actions.on;
    let with_location = matches!(view.place, LibraryPlace::Search(_) | LibraryPlace::Tag(_));
    let tiles = map_tiles(&view, &translator, with_location);
    match &view.place {
        LibraryPlace::Folder(_) => rsx! {
            LibraryGrid { folders, tiles, view: view.clone(), now, actions }
        },
        LibraryPlace::Search(text) if tiles.is_empty() => rsx! {
            SearchEmpty { text: text.as_str().to_owned(), on_clear: move |()| on.search.call(String::new()) }
        },
        LibraryPlace::Tag(_) if tiles.is_empty() => rsx! {
            p { class: "library-state__text", {translator.tr("library-tag-empty")} }
        },
        LibraryPlace::Search(_) | LibraryPlace::Tag(_) => rsx! {
            LibraryGrid { folders: Vec::new(), tiles, view: view.clone(), now, actions }
        },
        // A lixeira não passa por aqui: a `ReadyArea` mostra a `TrashView`.
        LibraryPlace::Trash => rsx! {},
    }
}

/// O título da área: a pasta, a tag, a busca ou a lixeira.
fn area_title(translator: &Translator, view: &LibraryView) -> String {
    match &view.place {
        LibraryPlace::Folder(Some(id)) => view
            .folders
            .folders
            .iter()
            .find(|summary| summary.id == *id)
            .map_or_else(
                || translator.tr("library-title-root"),
                |summary| summary.name.as_str().to_owned(),
            ),
        LibraryPlace::Folder(None) => translator.tr("library-title-root"),
        LibraryPlace::Tag(id) => view
            .tags
            .iter()
            .find(|summary| summary.id == *id)
            .map_or_default(|summary| summary.name.as_str().to_owned()),
        LibraryPlace::Search(text) => translator.tr_with(
            "library-title-search",
            &[("text", MessageArg::from(text.as_str()))],
        ),
        LibraryPlace::Trash => translator.tr("library-title-trash"),
    }
}

/// A linha sob o título: "5 mapas · 2 pastas", "3 mapas em toda a biblioteca"…
fn area_meta(translator: &Translator, view: &LibraryView) -> String {
    let maps = u32::try_from(view.maps.len()).unwrap_or(u32::MAX);
    let count = [("count", MessageArg::from(maps))];
    match &view.place {
        LibraryPlace::Folder(_) => {
            let folders = u32::try_from(subfolders(view).len()).unwrap_or(u32::MAX);
            let args = [
                ("maps", MessageArg::from(maps)),
                ("folders", MessageArg::from(folders)),
            ];
            translator.tr_with("library-meta-folder", &args)
        }
        LibraryPlace::Search(_) => translator.tr_with("library-meta-search", &count),
        LibraryPlace::Tag(_) => translator.tr_with("library-meta-tag", &count),
        LibraryPlace::Trash => translator.tr("library-trash-meta"),
    }
}

/// Os botões do cabeçalho: criar na pasta (e na busca), renomear e apagar
/// na tag; a lixeira tem os dela.
fn head_actions(
    translator: &Translator,
    place: &LibraryPlace,
    actions: &LibraryActions,
) -> Option<Element> {
    let actions = *actions;
    match place {
        LibraryPlace::Folder(_) | LibraryPlace::Search(_) => Some(rsx! {
            SecondaryButton {
                label: translator.tr("library-new-folder"),
                icon: IconName::Folder,
                onclick: move |_| actions.open(LibraryOverlay::NewItem(NewItemKind::Folder)),
            }
            PrimaryButton {
                label: translator.tr("library-new-map"),
                kind: PrimaryButtonKind::Button,
                inline: true,
                onclick: move |_| actions.open(LibraryOverlay::NewItem(NewItemKind::Map)),
            }
        }),
        LibraryPlace::Tag(tag) => Some(tag_actions(translator, tag, &actions)),
        LibraryPlace::Trash => None,
    }
}

fn tag_actions(translator: &Translator, tag: &TagId, actions: &LibraryActions) -> Element {
    let actions = *actions;
    let rename = tag.clone();
    let delete = tag.clone();
    rsx! {
        TextButton {
            label: translator.tr("library-rename-tag"),
            onclick: move |_| actions.open(LibraryOverlay::RenameTag(rename.clone())),
        }
        TextButton {
            label: translator.tr("library-delete-tag"),
            destructive: true,
            onclick: move |_| actions.open(LibraryOverlay::DeleteTag(delete.clone())),
        }
    }
}

/// O cabeçalho da área: título em Cormorant, a linha de contagem e as ações.
#[component]
fn LibraryHead(title: String, meta: String, #[props(default)] actions: Option<Element>) -> Element {
    rsx! {
        div { class: "library-head",
            div {
                h1 { class: "library-head__title", {title} }
                p { class: "library-head__meta", {meta} }
            }
            if let Some(actions) = actions {
                div { class: "library-head__actions", {actions} }
            }
        }
    }
}

/// A busca (na biblioteca toda) e a ordem dos mapas.
#[component]
fn LibraryTools(place: LibraryPlace, sort: MapSort, on: LibraryEvents) -> Element {
    let translator = use_translator();
    let typed = match &place {
        LibraryPlace::Search(text) => text.as_str().to_owned(),
        _ => String::new(),
    };
    rsx! {
        div { class: "library-tools",
            SearchField {
                value: typed,
                placeholder: translator.tr("library-search-placeholder"),
                aria_label: translator.tr("library-search-label"),
                clear_label: translator.tr("library-search-clear"),
                oninput: move |text: String| on.search.call(text),
                on_clear: move |()| on.search.call(String::new()),
            }
            label { class: "sort-select",
                {translator.tr("library-sort-label")}
                select {
                    onchange: move |event: FormEvent| {
                        if let Some(chosen) = sort_from(&event.value()) {
                            on.sort.call(chosen);
                        }
                    },
                    for option in SORTS {
                        option {
                            key: "{option.as_str()}",
                            value: option.as_str(),
                            selected: option == sort,
                            {translator.tr(sort_key(option))}
                        }
                    }
                }
            }
        }
    }
}

fn sort_from(value: &str) -> Option<MapSort> {
    SORTS.into_iter().find(|sort| sort.as_str() == value)
}

fn sort_key(sort: MapSort) -> &'static str {
    match sort {
        MapSort::Edited => "library-sort-edited",
        MapSort::Name => "library-sort-name",
        MapSort::Created => "library-sort-created",
    }
}

#[cfg(test)]
pub(crate) mod fixtures;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod thumbnail_tests;
