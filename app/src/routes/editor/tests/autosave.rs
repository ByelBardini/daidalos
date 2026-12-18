//! O salvamento na moldura: o estado na barra, o aviso, a edição travada no
//! conflito e a saída segurada pelo "Sair sem salvar?".

use std::cell::Cell;
use std::rc::Rc;

use daidalos_core::document::{DocumentName, MapDocument};
use dioxus::prelude::*;
use tokio::time::Instant;

use super::super::EditorFrame;
use super::super::autosave::MapSaving;
use crate::editor::frame::TitleCrumb;
use crate::editor::map_editing::MapEditing;
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{Listeners, mount, mouse, rerender};
use crate::services::LibraryFailure;
use crate::state::MapAutosave;

/// Em que pé o salvamento está quando a moldura abre.
#[derive(Clone, Copy, PartialEq)]
enum Moment {
    Saved,
    Failed,
    Conflict,
}

/// O autosave da versão 3 depois de uma mudança que terminou em `failure`.
fn after_failure(failure: LibraryFailure) -> MapAutosave {
    let now = Instant::now();
    let mut autosave = MapAutosave::new(3, 0);
    autosave.edited(1, now);
    autosave.retry_now(now);
    let job = autosave.due(now).expect("due at once");
    autosave.failed(job, &failure, now);
    autosave
}

fn autosave_at(moment: Moment) -> MapAutosave {
    match moment {
        Moment::Saved => MapAutosave::new(3, 0),
        Moment::Failed => after_failure(LibraryFailure::Storage),
        Moment::Conflict => after_failure(LibraryFailure::VersionConflict),
    }
}

/// Quantas vezes a moldura saiu para a biblioteca.
#[derive(Clone, Default)]
struct Exits(Rc<Cell<u32>>);

impl PartialEq for Exits {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[component]
fn SavingFrame(moment: Moment, exits: Exits) -> Element {
    let editing = use_signal(|| {
        let name = DocumentName::new("Cripta do Rei Afogado").expect("valid name");
        Some(MapEditing::new(MapDocument::new(name)))
    });
    let autosave = use_signal(move || autosave_at(moment));
    let saving = MapSaving {
        autosave,
        driver: None,
        on_reload: EventHandler::new(|()| {}),
        on_back: EventHandler::new(|()| {}),
    };
    let library = TitleCrumb {
        label: "Biblioteca".to_owned(),
        on_select: Some(EventHandler::new(move |()| exits.0.set(exits.0.get() + 1))),
    };
    let map = TitleCrumb {
        label: "Cripta do Rei Afogado".to_owned(),
        on_select: None,
    };
    let path = vec![library, map];
    rsx! { EditorFrame { path, editing, overlay: None, saving: Some(saving) } }
}

fn saving_frame(moment: Moment, exits: &Exits) -> (VirtualDom, Listeners) {
    let props = SavingFrameProps {
        moment,
        exits: exits.clone(),
    };
    let mut dom = VirtualDom::new_with_props(SavingFrame, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    let listeners = mount(&mut dom);
    (dom, listeners)
}

fn button<'html>(html: &'html str, label: &str) -> &'html str {
    html.split("<button")
        .find(|piece| piece.contains(label))
        .expect("the button is rendered")
}

/// Se o clique em `target` tenta sair: sai ou abre o diálogo.
fn tries_to_leave(moment: Moment, target: dioxus::core::ElementId) -> bool {
    let exits = Exits::default();
    let (mut dom, _) = saving_frame(moment, &exits);
    mouse(&dom, "click", target);
    rerender(&mut dom);
    exits.0.get() > 0 || dioxus_ssr::render(&dom).contains("Sair sem salvar?")
}

/// Clica em "Biblioteca" e devolve os ouvintes novos. O link não tem
/// atributo dinâmico: é o clique que tenta sair numa moldura igual.
fn click_library(moment: Moment, dom: &mut VirtualDom, listeners: &Listeners) -> Listeners {
    let library = listeners
        .of("click")
        .into_iter()
        .find(|target| tries_to_leave(moment, *target))
        .expect("the library link leaves");
    mouse(dom, "click", library);
    rerender(dom)
}

#[test]
fn a_saved_map_says_saved_and_has_no_notice() {
    let (dom, _) = saving_frame(Moment::Saved, &Exits::default());
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("role=\"status\">Salvo</span>"), "{html}");
    assert!(!html.contains("editor-notice"), "{html}");
}

#[test]
fn a_conflict_stops_the_editing_and_offers_to_reload() {
    let (dom, _) = saving_frame(Moment::Conflict, &Exits::default());
    let html = dioxus_ssr::render(&dom);
    assert!(
        button(&html, "Retângulo (R)").contains(" disabled"),
        "{html}"
    );
    assert!(button(&html, "Nota (N)").contains(" disabled"), "{html}");
    assert!(html.contains(">Salvamento parado</span>"), "{html}");
    assert!(html.contains(">Recarregar o mapa<"), "{html}");
    assert!(
        html.contains(
            "<span class=\"status-bar__hint\">Edição parada: recarregue o mapa para continuar.</span>"
        ),
        "{html}"
    );
    assert!(button(&html, "Nova camada").contains(" disabled"), "{html}");
}

#[test]
fn the_notice_sits_at_the_top_of_the_viewport() {
    let (dom, _) = saving_frame(Moment::Failed, &Exits::default());
    let html = dioxus_ssr::render(&dom);
    let viewport = html.find("class=\"editor-viewport\"").expect("viewport");
    let notice = html.find("class=\"editor-notice\"").expect("notice");
    let svg = html.find("class=\"viewport-canvas\"").expect("svg");
    assert!(viewport < notice && notice < svg, "{html}");
    assert!(html.contains(">Não salvo</span>"), "{html}");
    assert!(
        !button(&html, "Retângulo (R)").contains(" disabled"),
        "{html}"
    );
}

#[test]
fn leaving_a_saved_map_goes_without_asking() {
    let exits = Exits::default();
    let (mut dom, listeners) = saving_frame(Moment::Saved, &exits);
    click_library(Moment::Saved, &mut dom, &listeners);
    assert_eq!(exits.0.get(), 1);
    assert!(!dioxus_ssr::render(&dom).contains("Sair sem salvar?"));
}

#[test]
fn leaving_after_a_failed_save_asks_first_and_stay_closes_the_dialog() {
    let exits = Exits::default();
    let (mut dom, listeners) = saving_frame(Moment::Failed, &exits);
    let shown = click_library(Moment::Failed, &mut dom, &listeners);
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains(">Sair sem salvar?</h2>"), "{html}");
    assert!(html.contains("“Cripta do Rei Afogado”"), "{html}");
    assert_eq!(exits.0.get(), 0);

    mouse(&dom, "click", shown.with_attr("class", "secondary-button"));
    rerender(&mut dom);
    assert!(!dioxus_ssr::render(&dom).contains("Sair sem salvar?"));
    assert_eq!(exits.0.get(), 0);
}

#[test]
fn leave_without_saving_goes_out() {
    let exits = Exits::default();
    let (mut dom, listeners) = saving_frame(Moment::Failed, &exits);
    let shown = click_library(Moment::Failed, &mut dom, &listeners);
    let leave = shown.with_attr(
        "class",
        "primary-button primary-button--inline primary-button--destructive",
    );
    mouse(&dom, "click", leave);
    rerender(&mut dom);
    assert_eq!(exits.0.get(), 1);
    assert!(!dioxus_ssr::render(&dom).contains("Sair sem salvar?"));
}
