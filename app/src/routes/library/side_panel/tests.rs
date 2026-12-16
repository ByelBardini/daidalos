use super::*;
use crate::routes::library::fixtures::{folder, ravenloft_view, render_screen};

fn rows_of(view: &LibraryView) -> Vec<TreeRow> {
    tree_rows(view, &TreeExpansion::default())
}

fn names(rows: &[TreeRow]) -> Vec<String> {
    rows.iter()
        .map(|row| {
            row.name
                .as_ref()
                .map_or("<raiz>", FolderName::as_str)
                .to_owned()
        })
        .collect()
}

#[test]
fn the_open_folder_path_is_expanded_and_the_rest_closed() {
    let rows = rows_of(&ravenloft_view());
    assert_eq!(
        names(&rows),
        [
            "<raiz>",
            "Campanha de Ravenloft",
            "Castelo Ravenloft",
            "Vilarejo de Barovia",
            "Encontros avulsos",
            "Modelos"
        ]
    );
    let depths: Vec<u32> = rows.iter().map(|row| row.depth).collect();
    assert_eq!(depths, [0, 1, 2, 2, 1, 1]);
    let encontros = &rows[4];
    assert!(
        encontros.has_children && !encontros.expanded,
        "{encontros:?}"
    );
}

#[test]
fn opening_a_closed_folder_shows_its_children() {
    let view = ravenloft_view();
    let mut expansion = TreeExpansion::default();
    expansion.set(Some(FolderId::new("encontros")), true);
    let rows = tree_rows(&view, &expansion);
    assert!(names(&rows).contains(&"Covis".to_owned()), "{rows:?}");
}

#[test]
fn a_folder_cycle_does_not_loop() {
    let mut view = ravenloft_view();
    view.folders.folders = vec![
        folder("a", Some("b"), "A", 0),
        folder("b", Some("a"), "B", 0),
    ];
    let rows = tree_rows(&view, &TreeExpansion::default());
    assert_eq!(names(&rows), ["<raiz>"]);
}

#[test]
fn keys_walk_open_close_and_open_the_place() {
    let rows = rows_of(&ravenloft_view());
    let last = rows.len() - 1;
    assert_eq!(
        tree_key_action(&Key::ArrowDown, &rows, last),
        TreeKeyAction::Focus(last)
    );
    assert_eq!(
        tree_key_action(&Key::ArrowUp, &rows, 0),
        TreeKeyAction::Focus(0)
    );
    assert_eq!(
        tree_key_action(&Key::ArrowDown, &rows, 1),
        TreeKeyAction::Focus(2)
    );
    let encontros = Some(FolderId::new("encontros"));
    assert_eq!(
        tree_key_action(&Key::ArrowRight, &rows, 4),
        TreeKeyAction::Expand(encontros)
    );
    let ravenloft = Some(FolderId::new("ravenloft"));
    assert_eq!(
        tree_key_action(&Key::ArrowLeft, &rows, 1),
        TreeKeyAction::Collapse(ravenloft.clone())
    );
    assert_eq!(
        tree_key_action(&Key::Enter, &rows, 1),
        TreeKeyAction::Open(LibraryPlace::Folder(ravenloft))
    );
    assert_eq!(
        tree_key_action(&Key::ArrowLeft, &rows, 5),
        TreeKeyAction::Ignore
    );
}

#[test]
fn the_open_folder_is_the_current_page_in_the_tree() {
    let html = render_screen(ravenloft_view());
    let item = html
        .split("<li")
        .find(|item| item.contains("title=\"Campanha de Ravenloft\""))
        .expect("the folder is in the tree");
    assert!(item.contains("aria-current=\"page\""), "{item}");
    assert!(item.contains("aria-expanded=\"true\""), "{item}");
    assert!(item.contains("--depth:1"), "{item}");
    assert_eq!(html.matches("aria-current=\"page\"").count(), 1, "{html}");
}

#[test]
fn a_long_folder_name_keeps_the_whole_name_in_the_title() {
    let long = "Campanha de Ravenloft — segunda temporada, as brumas voltam!";
    assert_eq!(long.chars().count(), 60);
    let mut view = ravenloft_view();
    view.folders.folders.push(folder("longa", None, long, 1));
    let html = render_screen(view);
    let span = format!("<span class=\"side-item__name\" title=\"{long}\">{long}</span>");
    assert!(html.contains(&span), "{html}");
}

#[test]
fn tags_and_trash_sit_below_the_tree() {
    let html = render_screen(ravenloft_view());
    let tree = html.find("role=\"tree\"").expect("tree");
    let tag = html.find("title=\"masmorra\"").expect("tag");
    let trash = html.find("title=\"Lixeira\"").expect("trash");
    assert!(tree < tag && tag < trash, "{html}");
    assert!(
        html.contains("<span class=\"side-item__count\">11</span>"),
        "{html}"
    );
}

mod kits_item {
    use std::sync::Arc;

    use crate::routes::Route;
    use crate::routes::library::fixtures::dom_events::{
        Listeners, mount, mouse, press_with, rerender,
    };
    use crate::routes::library::fixtures::{ravenloft_view, render_screen};
    use crate::routes::routed_test_app::RoutedApp;
    use crate::test_support::ScriptedLibraryRepository;
    use dioxus::html::Modifiers;
    use dioxus::prelude::Key;

    fn library() -> (RoutedApp, Listeners) {
        let fake = Arc::new(ScriptedLibraryRepository::default());
        let mut app = RoutedApp::at(Route::Library {}, fake);
        let listeners = mount(&mut app.dom);
        (app, listeners)
    }

    #[tokio::test]
    async fn kits_sits_right_above_the_trash() {
        let fake = Arc::new(ScriptedLibraryRepository::default());
        let html = RoutedApp::at(Route::Library {}, fake).mount();
        let footer = html.find("side-trash").expect("the footer");
        let kits = html.find("title=\"Kits\"").expect("kits");
        let trash = html.find("title=\"Lixeira\"").expect("trash");
        assert!(footer < kits && kits < trash, "{html}");
    }

    #[tokio::test]
    async fn clicking_kits_opens_the_kits_route() {
        let (mut app, listeners) = library();
        mouse(
            &app.dom,
            "click",
            listeners.with_attr("id", "library-side-kits"),
        );
        app.settle().await;
        assert_eq!(app.route(), "/kits");
    }

    #[tokio::test]
    async fn enter_on_kits_opens_the_kits_route() {
        let (mut app, listeners) = library();
        let kits = listeners.with_attr("id", "library-side-kits");
        press_with(&app.dom, kits, Key::Enter, Modifiers::empty());
        app.settle().await;
        assert_eq!(app.route(), "/kits");
    }

    #[tokio::test]
    async fn another_key_on_kits_stays_in_the_library() {
        let (mut app, listeners) = library();
        let kits = listeners.with_attr("id", "library-side-kits");
        press_with(&app.dom, kits, Key::ArrowDown, Modifiers::empty());
        rerender(&mut app.dom);
        app.settle().await;
        assert_eq!(app.route(), "/");
    }

    #[test]
    fn without_the_link_in_context_there_is_no_kits_item() {
        let html = render_screen(ravenloft_view());
        assert!(!html.contains("title=\"Kits\""), "{html}");
    }
}
