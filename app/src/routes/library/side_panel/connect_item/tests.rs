use std::sync::Arc;

use dioxus::html::Modifiers;
use dioxus::prelude::Key;

use crate::routes::Route;
use crate::routes::library::fixtures::dom_events::{Listeners, mount, mouse, press_with};
use crate::routes::library::fixtures::{ravenloft_view, render_screen};
use crate::routes::routed_test_app::RoutedApp;
use crate::test_support::ScriptedLibraryRepository;

const DIALOG: &str = "aria-labelledby=\"connect-claude\"";

fn app_at(route: Route) -> RoutedApp {
    RoutedApp::at(route, Arc::new(ScriptedLibraryRepository::default()))
}

fn library() -> (RoutedApp, Listeners) {
    let mut app = app_at(Route::Library {});
    let listeners = mount(&mut app.dom);
    (app, listeners)
}

#[tokio::test]
async fn the_item_sits_between_kits_and_the_trash() {
    let html = app_at(Route::Library {}).mount();
    let kits = html.find("title=\"Kits\"").expect("kits");
    let connect = html.find("title=\"Conectar ao Claude\"").expect("connect");
    let trash = html.find("title=\"Lixeira\"").expect("trash");
    assert!(kits < connect && connect < trash, "{html}");
    assert!(!html.contains(DIALOG), "{html}");
}

#[tokio::test]
async fn clicking_the_item_opens_the_dialog() {
    let (mut app, listeners) = library();
    let item = listeners.with_attr("id", "library-side-connect");
    mouse(&app.dom, "click", item);
    let html = app.settle().await;
    assert!(html.contains(DIALOG), "{html}");
    assert!(html.contains("--mcp"), "{html}");
    assert_eq!(app.route(), "/");
}

#[tokio::test]
async fn enter_on_the_item_opens_the_dialog_and_other_keys_do_not() {
    let (mut app, listeners) = library();
    let item = listeners.with_attr("id", "library-side-connect");
    press_with(&app.dom, item, Key::ArrowDown, Modifiers::empty());
    assert!(!app.settle().await.contains(DIALOG));
    press_with(&app.dom, item, Key::Enter, Modifiers::empty());
    assert!(app.settle().await.contains(DIALOG));
}

#[tokio::test]
async fn the_kits_screen_keeps_the_item() {
    let html = app_at(Route::Kits {}).mount();
    assert!(html.contains("title=\"Conectar ao Claude\""), "{html}");
}

#[test]
fn without_the_link_in_context_there_is_no_item() {
    let html = render_screen(ravenloft_view());
    assert!(!html.contains("Conectar ao Claude"), "{html}");
}
