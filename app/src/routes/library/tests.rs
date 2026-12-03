//! Os testes da tela: cabeçalho, vista da tag, ordem e as classes do tema.

use daidalos_api::library::TagId;

use super::fixtures::{ravenloft_view, render_screen};
use super::*;

#[test]
fn the_folder_shows_its_counts_names_and_actions() {
    let html = render_screen(ravenloft_view());
    assert!(
        html.contains("<h1 class=\"library-head__title\">Campanha de Ravenloft</h1>"),
        "{html}"
    );
    assert!(html.contains(">5 mapas · 2 pastas</p>"), "{html}");
    for name in [
        "Cripta do Rei Afogado — térreo",
        "Cripta do Rei Afogado — catacumbas inundadas",
        "Taverna Sangue de Vinha",
        "Estrada para Vallaki",
        "Igreja de Vallaki",
    ] {
        assert!(html.contains(&format!(">{name}</span>")), "{name}: {html}");
    }
    assert!(
        html.contains("Nova pasta") && html.contains("Novo mapa"),
        "{html}"
    );
    assert!(
        html.contains("editado ontem") && html.contains("editado há 2 semanas"),
        "{html}"
    );
}

#[test]
fn the_tag_view_names_the_tag_and_offers_rename_and_delete() {
    let mut view = ravenloft_view();
    view.place = LibraryPlace::Tag(TagId::new("masmorra"));
    let html = render_screen(view);
    assert!(
        html.contains("<h1 class=\"library-head__title\">masmorra</h1>"),
        "{html}"
    );
    assert!(html.contains(">5 mapas com esta tag</p>"), "{html}");
    assert!(
        html.contains("Renomear tag") && html.contains("Apagar tag"),
        "{html}"
    );
    assert!(!html.contains("Novo mapa"), "{html}");
}

#[test]
fn the_sort_select_marks_the_current_order() {
    let mut view = ravenloft_view();
    view.sort = MapSort::Name;
    let html = render_screen(view);
    assert!(html.contains("value=\"name\" selected"), "{html}");
    assert!(
        html.contains("Última edição") && html.contains("Criação"),
        "{html}"
    );
}

#[test]
fn sort_values_round_trip() {
    for sort in SORTS {
        assert_eq!(sort_from(sort.as_str()), Some(sort));
    }
    assert_eq!(sort_from("size"), None);
}

#[test]
fn theme_has_the_library_screen_classes() {
    let theme = include_str!("../../../assets/theme.css");
    let expected = [
        ".library-frame",
        ".library-side",
        ".side-item__name",
        "text-overflow: ellipsis",
        ".side-item[aria-current='page']",
        ".side-item[data-active='true']",
        ".library-head__title",
        ".library-tools",
        ".sort-select",
        ".folder-tile__cover",
        ".map-grid",
        ".map-tile__thumb",
        ".map-tile__tags",
        ".library-state__title",
        ".skeleton-tile__line--short",
    ];
    let missing: Vec<&str> = expected
        .into_iter()
        .filter(|class| !theme.contains(class))
        .collect();
    assert!(missing.is_empty(), "theme.css misses {missing:?}");
}

#[test]
fn nothing_on_screen_shows_the_server_address() {
    let html = render_screen(ravenloft_view());
    assert!(
        !html.contains("127.0.0.1") && !html.contains("http"),
        "{html}"
    );
}
