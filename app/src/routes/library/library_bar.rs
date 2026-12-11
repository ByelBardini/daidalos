//! A barra da janela na biblioteca: a mesma `title-bar` do editor, sem
//! desfazer/refazer. O caminho vem do `breadcrumb` e cada nível antes do
//! último é um link que navega; depois vêm a versão do app e os controles.

use dioxus::prelude::*;

use crate::components::{WindowControls, WindowDragRegion, use_window_control_labels};
use crate::i18n::{MessageArg, Translator, use_translator};
use crate::state::{Crumb, CrumbLabel, LibraryPlace};

const BRAND_ICON: Asset = asset!("/assets/brand/daidalos-icon.svg");

/// O texto de um nível do caminho.
fn crumb_text(translator: &Translator, label: &CrumbLabel) -> String {
    match label {
        CrumbLabel::Library => translator.tr("library-crumb-library"),
        CrumbLabel::Folder(name) => name.as_str().to_owned(),
        CrumbLabel::Tag(name) => name.as_str().to_owned(),
        CrumbLabel::Search(text) => translator.tr_with(
            "library-crumb-search",
            &[("text", MessageArg::from(text.as_str()))],
        ),
        CrumbLabel::Trash => translator.tr("library-crumb-trash"),
    }
}

/// A barra (`header.title-bar`): marca, caminho clicável, área de arrastar e os
/// controles da janela.
#[component]
pub(super) fn LibraryBar(crumbs: Vec<Crumb>, on_open: EventHandler<LibraryPlace>) -> Element {
    let translator = use_translator();
    let window_labels = use_window_control_labels();
    let last = crumbs.len().saturating_sub(1);
    let version = translator.tr_with(
        "library-version",
        &[("version", MessageArg::from(env!("CARGO_PKG_VERSION")))],
    );
    rsx! {
        header { class: "title-bar",
            img { class: "title-bar__brand", src: BRAND_ICON, alt: translator.tr("app-name") }
            p { class: "title-bar__path",
                for (index, crumb) in crumbs.into_iter().enumerate() {
                    if index == last {
                        span { key: "{index}", class: "title-bar__map", {crumb_text(&translator, &crumb.label)} }
                    } else {
                        CrumbLink { key: "{index}", text: crumb_text(&translator, &crumb.label), place: crumb.place, on_open }
                    }
                }
            }
            WindowDragRegion {}
            span { class: "title-bar__version", {version} }
            WindowControls { labels: window_labels }
        }
    }
}

/// Um nível do caminho que navega para o lugar dele.
#[component]
fn CrumbLink(text: String, place: LibraryPlace, on_open: EventHandler<LibraryPlace>) -> Element {
    rsx! {
        span { class: "title-bar__library",
            a {
                href: "#",
                onclick: move |event: MouseEvent| {
                    event.prevent_default();
                    on_open.call(place.clone());
                },
                {text}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use daidalos_api::maps::SearchText;

    use crate::routes::library::fixtures::{ravenloft_view, render_screen};
    use crate::state::LibraryPlace;

    #[test]
    fn the_path_links_the_library_and_ends_on_the_open_folder() {
        let html = render_screen(ravenloft_view());
        assert!(
            html.contains("<span class=\"title-bar__library\"><a href=\"#\">Biblioteca</a></span>"),
            "{html}"
        );
        assert!(
            html.contains("<span class=\"title-bar__map\">Campanha de Ravenloft</span>"),
            "{html}"
        );
    }

    #[test]
    fn the_bar_has_neither_account_nor_history_buttons() {
        let html = render_screen(ravenloft_view());
        assert!(!html.contains("title-bar__account"), "{html}");
        assert!(!html.contains("Sair da conta"), "{html}");
        assert!(
            !html.contains("Desfazer") && !html.contains("Refazer"),
            "{html}"
        );
    }

    #[test]
    fn the_bar_shows_the_app_version_after_the_path() {
        let html = render_screen(ravenloft_view());
        // Sem janela no teste, os controles não são desenhados: a versão é o
        // último filho da barra.
        let end_of_bar = format!(
            "</p><span class=\"title-bar__version\">versão {}</span></header>",
            env!("CARGO_PKG_VERSION")
        );
        assert!(html.contains(&end_of_bar), "{html}");
    }

    #[test]
    fn a_search_ends_the_path_on_the_searched_text() {
        let mut view = ravenloft_view();
        view.place = LibraryPlace::Search(SearchText::new("cripta").expect("valid search"));
        let html = render_screen(view);
        assert!(
            html.contains("<span class=\"title-bar__map\">Busca “cripta”</span>"),
            "{html}"
        );
    }
}
