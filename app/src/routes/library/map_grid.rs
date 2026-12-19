//! A área de uma pasta: as subpastas em linhas com fio e os mapas em grade de
//! miniaturas (nome, pasta na busca e na tag, data relativa e tags).

use daidalos_api::folders::FolderSummary;
use daidalos_api::library::{FolderId, MapId};
use daidalos_api::maps::MapSummary;
use dioxus::prelude::*;

use super::drag_drop::{DropZone, drop_class};
use super::item_menu::{ItemCommand, ItemMenu, LibraryActions, LibraryOverlay, item_dom_id};
use super::map_thumbnail::MapThumbnail;
use super::rename_field::{RenameField, RenameSubject};
use crate::components::{Icon, IconButton, IconButtonSize, IconName};
use crate::i18n::relative_time::{LocalNow, format_edited, format_full_date, relative_age};
use crate::i18n::{MessageArg, Translator, use_translator};
use crate::state::{CrumbLabel, LibraryItem, LibraryView, Thumbnails, folder_path};

/// Separador das tags de um cartão (a caixa alta vem do CSS).
const TAG_SEPARATOR: &str = " · ";
/// Separador dos níveis do caminho de um resultado.
const PATH_SEPARATOR: &str = " / ";

/// Um cartão da grade: o resumo do mapa e, na busca e na tag, onde ele mora.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct MapTileModel {
    summary: MapSummary,
    location: Option<String>,
}

/// Os cartões dos mapas da vista; com `with_location`, cada um diz a pasta.
pub(super) fn map_tiles(
    view: &LibraryView,
    translator: &Translator,
    with_location: bool,
) -> Vec<MapTileModel> {
    let tile = |summary: &MapSummary| MapTileModel {
        location: with_location.then(|| map_location(view, summary.folder_id.as_ref(), translator)),
        summary: summary.clone(),
    };
    view.maps.iter().map(tile).collect()
}

/// "Campanha de Ravenloft / Castelo Ravenloft"; na raiz, "Biblioteca".
fn map_location(view: &LibraryView, folder: Option<&FolderId>, translator: &Translator) -> String {
    let crumbs = folder_path(view, folder);
    let names: Vec<&str> = crumbs
        .iter()
        .filter_map(|crumb| match &crumb.label {
            CrumbLabel::Folder(name) => Some(name.as_str()),
            _ => None,
        })
        .collect();
    if names.is_empty() {
        return translator.tr("library-crumb-library");
    }
    names.join(PATH_SEPARATOR)
}

/// Uma grade só (`ul.map-grid`): as subpastas primeiro, em cartões do tamanho
/// dos mapas, depois os mapas na ordem da vista. Cada pasta aceita o item
/// arrastado quando o `can_drop` deixa.
#[component]
pub(super) fn LibraryGrid(
    folders: Vec<FolderSummary>,
    tiles: Vec<MapTileModel>,
    view: LibraryView,
    now: LocalNow,
    actions: LibraryActions,
) -> Element {
    let drag = actions.drag.read();
    // Sem a ligação das miniaturas (testes, mockup) o cartão fica no grid.
    let thumbnails = try_use_context::<Signal<Thumbnails>>();
    let image_of = move |id: &MapId| thumbnails?.read().image(id).map(str::to_owned);
    rsx! {
        ul { class: "map-grid",
            for folder in folders {
                FolderTile {
                    key: "folder-{folder.id.as_str()}",
                    zone: DropZone::of(&drag, &view, Some(&folder.id)),
                    dragging: drag.is_dragging(&LibraryItem::Folder(folder.id.clone())),
                    folder,
                    actions,
                }
            }
            for tile in tiles {
                MapTile {
                    key: "map-{tile.summary.id.as_str()}",
                    dragging: drag.is_dragging(&LibraryItem::Map(tile.summary.id.clone())),
                    image: image_of(&tile.summary.id),
                    tile,
                    now,
                    actions,
                }
            }
        }
    }
}

/// `map-tile`, com `--renaming` no renomear e `--dragging` no arraste.
fn tile_class(renaming: bool, dragging: bool) -> &'static str {
    match (renaming, dragging) {
        (true, _) => "map-tile map-tile--renaming",
        (false, true) => "map-tile map-tile--dragging",
        (false, false) => "map-tile",
    }
}

/// Um cartão: miniatura, nome, pasta (busca e tag), data relativa com a data
/// completa no `title`, tags e o "…". Duplo clique e Enter abrem o mapa; F2,
/// Del e Shift+F10 são os atalhos do menu.
#[component]
fn MapTile(
    tile: MapTileModel,
    image: Option<String>,
    now: LocalNow,
    dragging: bool,
    actions: LibraryActions,
) -> Element {
    let summary = tile.summary;
    let item = LibraryItem::Map(summary.id.clone());
    let renaming = actions.is_open(&LibraryOverlay::Rename(item.clone()));
    let menu_open = actions.is_open(&LibraryOverlay::Menu(item.clone()));
    let name = summary.name.as_str().to_owned();
    let (key_item, menu_item, drag_item) = (item.clone(), item.clone(), item.clone());
    let (renamed_item, kept_item) = (item.clone(), item.clone());
    rsx! {
        li {
            id: item_dom_id(&item),
            class: tile_class(renaming, dragging),
            tabindex: "0",
            draggable: (!renaming && !menu_open).to_string(),
            ondoubleclick: move |_| {
                if !renaming {
                    actions.run(ItemCommand::Open, &item);
                }
            },
            onkeydown: move |event: KeyboardEvent| actions.on_item_key(&key_item, &event),
            oncontextmenu: move |event: MouseEvent| actions.on_context_menu(&menu_item, &event),
            ondragstart: move |_| actions.drag_start(drag_item.clone()),
            ondragend: move |_| actions.drag_end(),
            MapThumbnail { preview: summary.preview, id: summary.id.clone(), image }
            if renaming {
                RenameField {
                    subject: RenameSubject::Map { id: summary.id.clone(), doc_version: summary.doc_version },
                    initial: name.clone(),
                    on_rename: move |request| {
                        actions.close_to(&renamed_item);
                        actions.on.rename.call(request);
                    },
                    on_cancel: move |()| actions.close_to(&kept_item),
                }
            } else {
                MapTileText { summary: summary.clone(), location: tile.location, now, actions }
            }
            if menu_open {
                ItemMenu { item: LibraryItem::Map(summary.id.clone()), name, actions }
            }
        }
    }
}

/// O texto do cartão e o "…" que abre o menu.
#[component]
fn MapTileText(
    summary: MapSummary,
    location: Option<String>,
    now: LocalNow,
    actions: LibraryActions,
) -> Element {
    let translator = use_translator();
    let name = summary.name.as_str().to_owned();
    let edited = format_edited(&translator, relative_age(summary.updated_at, now));
    let edited_full = format_full_date(&translator, summary.updated_at, now.offset);
    let tags = tag_line(&summary);
    let actions_label = translator.tr_with(
        "library-map-actions",
        &[("name", MessageArg::from(name.as_str()))],
    );
    let menu = LibraryOverlay::Menu(LibraryItem::Map(summary.id.clone()));
    rsx! {
        div { class: "map-tile__row",
            div { class: "map-tile__text",
                span { class: "map-tile__name", {name} }
                if let Some(location) = location {
                    span { class: "map-tile__path", {location} }
                }
                span { class: "map-tile__meta", title: "{edited_full}", {edited} }
                if let Some(tags) = tags {
                    span { class: "map-tile__tags", {tags} }
                }
            }
            // O Enter no "…" é do menu: não sobe para abrir o mapa.
            span { onkeydown: move |event: KeyboardEvent| event.stop_propagation(),
                IconButton {
                    icon: IconName::MoreHorizontal,
                    aria_label: actions_label,
                    size: IconButtonSize::Small,
                    onclick: move |_| actions.open(menu.clone()),
                }
            }
        }
    }
}

/// Um cartão de pasta: capa com o ícone grande, nome, "3 mapas · 1 pasta" e
/// o "…". Duplo clique e Enter abrem a pasta, como o mapa ao lado; o item
/// arrastado pode ser solto sobre ela.
#[component]
fn FolderTile(
    folder: FolderSummary,
    zone: DropZone,
    dragging: bool,
    actions: LibraryActions,
) -> Element {
    let item = LibraryItem::Folder(folder.id.clone());
    let renaming = actions.is_open(&LibraryOverlay::Rename(item.clone()));
    let menu_open = actions.is_open(&LibraryOverlay::Menu(item.clone()));
    let name = folder.name.as_str().to_owned();
    let (key_item, menu_item, drag_item) = (item.clone(), item.clone(), item.clone());
    let (renamed_item, kept_item) = (item.clone(), item.clone());
    let target = Some(folder.id.clone());
    let (over_target, leave_target, drop_target) = (target.clone(), target.clone(), target);
    rsx! {
        li {
            id: item_dom_id(&item),
            class: format!("map-tile {}", drop_class("folder-tile", zone, dragging)),
            tabindex: "0",
            draggable: (!renaming && !menu_open).to_string(),
            ondoubleclick: move |_| {
                if !renaming {
                    actions.run(ItemCommand::Open, &item);
                }
            },
            onkeydown: move |event: KeyboardEvent| actions.on_item_key(&key_item, &event),
            oncontextmenu: move |event: MouseEvent| actions.on_context_menu(&menu_item, &event),
            ondragstart: move |_| actions.drag_start(drag_item.clone()),
            ondragend: move |_| actions.drag_end(),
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
            div { class: "folder-tile__cover", "aria-hidden": "true",
                Icon { name: IconName::Folder }
            }
            if renaming {
                RenameField {
                    subject: RenameSubject::Folder(folder.id.clone()),
                    initial: name.clone(),
                    on_rename: move |request| {
                        actions.close_to(&renamed_item);
                        actions.on.rename.call(request);
                    },
                    on_cancel: move |()| actions.close_to(&kept_item),
                }
            } else {
                FolderTileText { folder: folder.clone(), actions }
            }
            if menu_open {
                ItemMenu { item: LibraryItem::Folder(folder.id.clone()), name, actions }
            }
        }
    }
}

/// O texto do cartão de pasta e o "…" que abre o menu.
#[component]
fn FolderTileText(folder: FolderSummary, actions: LibraryActions) -> Element {
    let translator = use_translator();
    let name = folder.name.as_str().to_owned();
    let contents = translator.tr_with(
        "library-meta-folder",
        &[
            ("maps", MessageArg::from(folder.map_count)),
            ("folders", MessageArg::from(folder.folder_count)),
        ],
    );
    let actions_label = translator.tr_with(
        "library-map-actions",
        &[("name", MessageArg::from(name.as_str()))],
    );
    let menu = LibraryOverlay::Menu(LibraryItem::Folder(folder.id.clone()));
    rsx! {
        div { class: "map-tile__row",
            div { class: "map-tile__text",
                span { class: "map-tile__name", {name} }
                span { class: "map-tile__meta", {contents} }
            }
            // O Enter no "…" é do menu: não sobe para abrir a pasta.
            span { onkeydown: move |event: KeyboardEvent| event.stop_propagation(),
                IconButton {
                    icon: IconName::MoreHorizontal,
                    aria_label: actions_label,
                    size: IconButtonSize::Small,
                    onclick: move |_| actions.open(menu.clone()),
                }
            }
        }
    }
}

/// As tags do mapa separadas por " · "; sem tag, nada.
fn tag_line(summary: &MapSummary) -> Option<String> {
    let names: Vec<&str> = summary.tags.iter().map(|tag| tag.name.as_str()).collect();
    (!names.is_empty()).then(|| names.join(TAG_SEPARATOR))
}

#[cfg(test)]
mod tests {
    use daidalos_api::library::TagId;

    use super::*;
    use crate::routes::library::fixtures::{folder, map, ravenloft_view, render_screen, tag_ref};
    use crate::state::{LibraryPlace, LoadState};

    #[test]
    fn a_tile_shows_name_relative_date_full_date_and_tags() {
        let html = render_screen(ravenloft_view());
        assert!(html.contains("Cripta do Rei Afogado — térreo"), "{html}");
        assert!(
            html.contains("title=\"2 de dezembro de 2026, 14:08\">editado há 12 minutos</span>"),
            "{html}"
        );
        assert!(
            html.contains("<span class=\"map-tile__tags\">masmorra · sessão 14</span>"),
            "{html}"
        );
        assert!(
            html.contains("aria-label=\"Ações de Cripta do Rei Afogado — térreo\""),
            "{html}"
        );
    }

    #[test]
    fn a_map_without_tags_has_no_tag_line() {
        let html = render_screen(ravenloft_view());
        let church = html
            .split("class=\"map-tile\"")
            .find(|tile| tile.contains("Igreja de Vallaki"))
            .expect("the church tile is shown");
        assert!(!church.contains("map-tile__tags"), "{church}");
    }

    #[test]
    fn subfolders_are_tiles_with_their_contents() {
        let html = render_screen(ravenloft_view());
        let castle = html
            .split("class=\"map-tile folder-tile\"")
            .skip(1)
            .find(|tile| tile.contains("Castelo Ravenloft"))
            .expect("the castle is a folder tile");
        assert!(castle.contains("folder-tile__cover"), "{castle}");
        assert!(castle.contains(">7 mapas<"), "{castle}");
        assert!(
            castle.contains("aria-label=\"Ações de Castelo Ravenloft\""),
            "{castle}"
        );
    }

    #[test]
    fn folders_come_before_maps_in_one_grid() {
        let html = render_screen(ravenloft_view());
        assert_eq!(html.matches("class=\"map-grid\"").count(), 1, "{html}");
        let last_folder = html.rfind("folder-tile__cover").expect("a folder tile");
        let first_map = html.find("map-tile__thumb").expect("a map tile");
        assert!(last_folder < first_map, "{html}");
        assert!(!html.contains("library-section-title"), "{html}");
    }

    #[test]
    fn in_a_tag_each_map_shows_its_folder() {
        let mut view = ravenloft_view();
        view.place = LibraryPlace::Tag(TagId::new("masmorra"));
        let mut kobold = map("Covil do kobold", Some("encontros"), 0);
        kobold.tags = vec![tag_ref("masmorra")];
        let mut argynvost = map("Cripta de Argynvost", Some("castelo"), 0);
        argynvost.tags = vec![tag_ref("masmorra")];
        view.maps = vec![argynvost, kobold, map("Na raiz", None, 0)];
        view.load = LoadState::Ready;
        let html = render_screen(view);
        let paths = [
            "Campanha de Ravenloft / Castelo Ravenloft",
            "Encontros avulsos",
            "Biblioteca",
        ];
        for path in paths {
            let span = format!("<span class=\"map-tile__path\">{path}</span>");
            assert!(html.contains(&span), "{path}: {html}");
        }
        assert!(!html.contains("folder-tile"), "{html}");
    }

    #[test]
    fn a_folder_view_does_not_repeat_the_folder_on_each_tile() {
        let html = render_screen(ravenloft_view());
        assert!(!html.contains("map-tile__path"), "{html}");
    }

    #[test]
    fn location_of_an_unknown_folder_is_the_library() {
        let view = LibraryView {
            folders: daidalos_api::folders::FolderListResponse {
                folders: vec![folder("castelo", None, "Castelo", 0)],
                root_map_count: 0,
            },
            ..LibraryView::default()
        };
        let translator = Translator::pt_br().expect("pt-BR loads");
        let unknown = FolderId::new("sumiu");
        assert_eq!(
            map_location(&view, Some(&unknown), &translator),
            "Biblioteca"
        );
    }
}
