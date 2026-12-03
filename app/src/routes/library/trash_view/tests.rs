//! Os testes da lixeira: as linhas, a vazia, o aviso e as confirmações.

use daidalos_api::library::UnixMillis;
use daidalos_api::maps::MapPreview;
use daidalos_core::document::{DocumentName, MapDocument};

use super::*;
use crate::routes::library::fixtures::dom_events::{Listeners, mount, mouse, rerender};
use crate::routes::library::fixtures::{EventLog, NOW, render_screen, screen_dom};
use crate::state::{LibraryPlace, LibraryView, LoadState};

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
const PURGE_ROW: &str = "text-button text-button--destructive";
const CONFIRM: &str = "primary-button primary-button--inline primary-button--destructive";

fn trashed(kind: TrashKind, name: &str, origin: Option<&str>, deleted_at: i64) -> TrashItem {
    TrashItem {
        kind,
        id: name.to_owned(),
        name: name.to_owned(),
        origin: origin.map(str::to_owned),
        deleted_at: UnixMillis::new(deleted_at),
        purge_at: UnixMillis::new(deleted_at + 30 * DAY),
        preview: None,
        contents: None,
    }
}

fn folder_item(name: &str, origin: Option<&str>, deleted_at: i64, inside: (u32, u32)) -> TrashItem {
    let (maps, folders) = inside;
    TrashItem {
        contents: Some(TrashContents { maps, folders }),
        ..trashed(TrashKind::Folder, name, origin, deleted_at)
    }
}

fn map_item(name: &str, origin: Option<&str>, deleted_at: i64) -> TrashItem {
    let document = MapDocument::new(DocumentName::new(name).expect("valid map name"));
    TrashItem {
        preview: Some(MapPreview::of(&document)),
        ..trashed(TrashKind::Map, name, origin, deleted_at)
    }
}

/// `#lixeira`: as duas pastas e os dois mapas da tela aprovada.
fn mockup_items() -> Vec<TrashItem> {
    vec![
        folder_item(
            "Castelo Ravenloft",
            Some("Campanha de Ravenloft"),
            NOW - 10 * MINUTE,
            (7, 1),
        ),
        folder_item("Estradas", None, NOW - 4 * DAY, (2, 0)),
        map_item("Covil do kobold", Some("Encontros avulsos"), NOW - 12 * DAY),
        map_item("Ponte de Tser", None, NOW + 20 * HOUR - 30 * DAY),
    ]
}

fn trash_view(items: Vec<TrashItem>) -> LibraryView {
    LibraryView {
        place: LibraryPlace::Trash,
        load: LoadState::Ready,
        trash: items,
        ..LibraryView::default()
    }
}

#[test]
fn a_folder_row_tells_what_went_along_where_from_and_when_it_goes() {
    let html = render_screen(trash_view(mockup_items()));
    assert!(
        html.contains("<h1 class=\"library-head__title\">Lixeira</h1>"),
        "{html}"
    );
    assert!(
        html.contains("Cada item some de vez 30 dias depois de apagado."),
        "{html}"
    );
    assert!(
        html.contains(
            "Pasta com 7 mapas e 1 pasta · de Campanha de Ravenloft · apagada hoje · some em 30 dias"
        ),
        "{html}"
    );
    assert!(
        html.contains("Pasta com 2 mapas · de Biblioteca · apagada há 4 dias · some em 26 dias"),
        "{html}"
    );
    assert!(html.contains(">Esvaziar lixeira</button>"), "{html}");
}

#[test]
fn a_map_row_has_its_thumbnail_origin_and_term() {
    let html = render_screen(trash_view(mockup_items()));
    assert!(
        html.contains("de Encontros avulsos · apagado há 12 dias · some em 18 dias"),
        "{html}"
    );
    assert!(html.contains("map-grid-Covil-do-kobold"), "{html}");
    assert!(html.contains(">Restaurar</button>"), "{html}");
    assert!(html.contains(">Apagar de vez</button>"), "{html}");
}

#[test]
fn a_map_from_the_root_comes_from_the_library_and_goes_tomorrow_on_its_last_day() {
    let html = render_screen(trash_view(mockup_items()));
    assert!(
        html.contains("de Biblioteca · apagado há 29 dias · some amanhã"),
        "{html}"
    );
}

#[test]
fn an_empty_trash_says_so_and_offers_nothing_to_empty() {
    let html = render_screen(trash_view(Vec::new()));
    assert!(
        html.contains("A lixeira está vazia. O que você apagar fica aqui por 30 dias."),
        "{html}"
    );
    assert!(!html.contains("Esvaziar lixeira"), "{html}");
    assert!(!html.contains("trash-list"), "{html}");
}

#[test]
fn the_orphan_restore_notice_shows_on_top() {
    let mut view = trash_view(mockup_items());
    view.notice = Some(LibraryNotice::RestoredToRoot {
        name: "Ponte de Tser".to_owned(),
        origin: Some("Estradas".to_owned()),
    });
    let html = render_screen(view);
    assert!(html.contains("role=\"status\""), "{html}");
    assert!(
        html.contains(
            "“Ponte de Tser” voltou para Biblioteca: a pasta “Estradas” está na lixeira."
        ),
        "{html}"
    );
}

fn mounted(items: Vec<TrashItem>, log: &EventLog) -> (VirtualDom, Listeners) {
    let mut dom = screen_dom(trash_view(items), log);
    let listeners = mount(&mut dom);
    (dom, listeners)
}

fn click(dom: &mut VirtualDom, listeners: &Listeners, class: &str) -> Listeners {
    mouse(dom, "click", listeners.with_attr("class", class));
    rerender(dom)
}

#[test]
fn purging_a_map_asks_first_and_only_the_dialog_purges() {
    let log = EventLog::default();
    let kobold = map_item("Covil do kobold", Some("Encontros avulsos"), NOW - 12 * DAY);
    let (mut dom, listeners) = mounted(vec![kobold], &log);
    let dialog = click(&mut dom, &listeners, PURGE_ROW);
    let html = dioxus_ssr::render(&dom);
    assert!(log.entries().is_empty(), "{:?}", log.entries());
    assert!(html.contains("role=\"alertdialog\""), "{html}");
    assert!(html.contains("Apagar “Covil do kobold” de vez?"), "{html}");
    assert!(html.contains("Isso não tem volta."), "{html}");
    click(&mut dom, &dialog, CONFIRM);
    let entries = log.entries();
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert!(entries[0].starts_with("purge TrashItem"), "{entries:?}");
    assert!(!dioxus_ssr::render(&dom).contains("alertdialog"));
}

#[test]
fn purging_a_folder_counts_the_maps_inside() {
    let log = EventLog::default();
    let castle = folder_item("Castelo Ravenloft", None, NOW, (7, 1));
    let (mut dom, listeners) = mounted(vec![castle], &log);
    click(&mut dom, &listeners, PURGE_ROW);
    let html = dioxus_ssr::render(&dom);
    assert!(
        html.contains(
            "A pasta e os 7 mapas dentro dela serão apagados de vez. Isso não tem volta."
        ),
        "{html}"
    );
}

#[test]
fn emptying_counts_everything_and_cancel_keeps_it() {
    let log = EventLog::default();
    let mut items = mockup_items();
    items[0] = folder_item("Castelo Ravenloft", None, NOW, (7, 0));
    let (mut dom, listeners) = mounted(items, &log);
    let dialog = click(&mut dom, &listeners, "secondary-button");
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("Esvaziar a lixeira?"), "{html}");
    assert!(
        html.contains("11 mapas e 2 pastas serão apagados de vez. Isso não tem volta."),
        "{html}"
    );
    click(&mut dom, &dialog, "secondary-button");
    assert!(log.entries().is_empty(), "{:?}", log.entries());
    assert!(!dioxus_ssr::render(&dom).contains("alertdialog"));
}

#[test]
fn emptying_confirmed_empties() {
    let log = EventLog::default();
    let (mut dom, listeners) = mounted(mockup_items(), &log);
    let dialog = click(&mut dom, &listeners, "secondary-button");
    click(&mut dom, &dialog, CONFIRM);
    assert_eq!(log.entries(), ["empty_trash ()"]);
}

#[test]
fn restore_goes_straight_to_the_driver() {
    let log = EventLog::default();
    let bridge = map_item("Ponte de Tser", Some("Estradas"), NOW);
    let (mut dom, listeners) = mounted(vec![bridge], &log);
    click(
        &mut dom,
        &listeners,
        "secondary-button secondary-button--small",
    );
    let entries = log.entries();
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert!(entries[0].starts_with("restore TrashItem"), "{entries:?}");
    assert!(entries[0].contains("Ponte de Tser"), "{entries:?}");
}

#[test]
fn totals_count_each_folder_and_what_it_holds() {
    assert_eq!(
        trash_totals(&mockup_items()),
        TrashContents {
            maps: 11,
            folders: 3
        }
    );
    assert_eq!(
        trash_totals(&[]),
        TrashContents {
            maps: 0,
            folders: 0
        }
    );
}
