use std::cell::Cell;
use std::rc::Rc;

use dioxus::core::{ElementId, Mutation};
use dioxus::html::{
    PlatformEventData, SerializedHtmlEventConverter, SerializedMouseData, set_event_converter,
};

use super::*;
use crate::i18n::Translator;

fn render_title() -> String {
    let mut dom = VirtualDom::new(|| rsx! { TitleBar {} });
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

#[test]
fn shows_the_untitled_map_inside_the_library() {
    let html = render_title();
    assert!(
        html.contains("<span class=\"title-bar__library\">Biblioteca</span>"),
        "{html}"
    );
    assert!(
        html.contains("<span class=\"title-bar__map\">Mapa sem nome</span>"),
        "{html}"
    );
}

/// "Biblioteca" e "Campanha" clicáveis, "Cripta" o mapa; o clique conta.
#[component]
fn TitleWithPath(recorder: ClickRecorder) -> Element {
    let calls = recorder.calls;
    let link = |label: &str| {
        let calls = Rc::clone(&calls);
        TitleCrumb {
            label: label.to_owned(),
            on_select: Some(EventHandler::new(move |()| calls.set(calls.get() + 1))),
        }
    };
    let map = TitleCrumb {
        label: "Cripta".to_owned(),
        on_select: None,
    };
    rsx! { TitleBar { path: vec![link("Biblioteca"), link("Campanha"), map] } }
}

fn path_dom(recorder: &ClickRecorder) -> VirtualDom {
    let props = TitleWithPathProps {
        recorder: recorder.clone(),
    };
    let dom = VirtualDom::new_with_props(TitleWithPath, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    dom
}

#[test]
fn the_path_links_every_level_and_ends_on_the_map() {
    let mut dom = path_dom(&ClickRecorder::default());
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    let library = html
        .find("<span class=\"title-bar__library\"><a href=\"#\">Biblioteca</a></span>")
        .expect("the library links back");
    let folder = html
        .find("<span class=\"title-bar__library\"><a href=\"#\">Campanha</a></span>")
        .expect("the folder links back");
    let map = html
        .find("<span class=\"title-bar__map\">Cripta</span>")
        .expect("the map closes the path");
    assert!(library < folder && folder < map, "{html}");
    assert!(!html.contains("Mapa sem nome"), "{html}");
}

#[test]
fn clicking_a_level_calls_its_handler() {
    let recorder = ClickRecorder::default();
    let mut dom = path_dom(&recorder);
    let edits = dom.rebuild_to_vec().edits;
    let links: Vec<ElementId> = edits
        .iter()
        .filter_map(|edit| match edit {
            Mutation::NewEventListener { name, id } if name == "click" => Some(*id),
            _ => None,
        })
        .collect();
    set_event_converter(Box::new(SerializedHtmlEventConverter));
    // Desfazer e refazer estão desabilitados: os dois cliques são os links.
    for link in links {
        let click = PlatformEventData::new(Box::new(SerializedMouseData::default()));
        dom.runtime()
            .handle_event("click", Event::new(Rc::new(click), true), link);
    }
    assert_eq!(recorder.calls.get(), 2);
}

#[test]
fn undo_and_redo_are_disabled() {
    let html = render_title();
    for label in ["Desfazer (Ctrl+Z)", "Refazer (Ctrl+Y)"] {
        let button = html
            .split("<button")
            .find(|piece| piece.contains(label))
            .expect("the title bar renders both history buttons");
        assert!(button.contains(" disabled"), "{label} enabled: {html}");
    }
}

#[test]
fn brand_icon_is_named_for_screen_readers() {
    let html = render_title();
    assert!(html.contains("alt=\"Daidalos\""), "{html}");
}

/// Quantas vezes um nível do caminho foi clicado.
#[derive(Clone, Default)]
struct ClickRecorder {
    calls: Rc<Cell<u32>>,
}

impl PartialEq for ClickRecorder {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.calls, &other.calls)
    }
}

struct StillWindow;

impl crate::services::WindowChrome for StillWindow {
    fn minimize(&self) {}
    fn toggle_maximize(&self) {}
    fn is_maximized(&self) -> bool {
        false
    }
    fn close(&self) {}
    fn start_drag(&self) {}
}

#[component]
fn TitleInWindow() -> Element {
    use_context_provider(|| {
        crate::services::WindowChromeHandle::new(Rc::new(StillWindow), Signal::new(false))
    });
    rsx! { TitleBar {} }
}

#[test]
fn in_the_frameless_window_the_controls_close_the_bar_after_the_history() {
    let mut dom = VirtualDom::new(TitleInWindow);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    let close = html.find("aria-label=\"Fechar\"").expect("close");
    let drag = html.find("class=\"window-drag\"").expect("drag region");
    let undo = html.find("Desfazer (Ctrl+Z)").expect("undo");
    assert!(drag < undo && undo < close, "{html}");
    assert!(html.contains("aria-label=\"Minimizar\""), "{html}");
}

#[test]
fn the_bar_has_no_account_nor_sign_out() {
    let html = render_title();
    assert!(!html.contains("title-bar__account"), "{html}");
    assert!(!html.contains("Sair da conta"), "{html}");
}

/// Quantas vezes desfazer e refazer foram chamados.
#[derive(Clone, Default)]
struct HistoryRecorder {
    undos: Rc<Cell<u32>>,
    redos: Rc<Cell<u32>>,
}

impl PartialEq for HistoryRecorder {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.undos, &other.undos)
    }
}

#[component]
fn TitleWithHistory(can_undo: bool, can_redo: bool, recorder: HistoryRecorder) -> Element {
    let (undos, redos) = (recorder.undos, recorder.redos);
    let history = TitleBarHistory {
        can_undo,
        can_redo,
        on_undo: EventHandler::new(move |()| undos.set(undos.get() + 1)),
        on_redo: EventHandler::new(move |()| redos.set(redos.get() + 1)),
    };
    rsx! { TitleBar { history } }
}

fn history_dom(can_undo: bool, can_redo: bool, recorder: &HistoryRecorder) -> VirtualDom {
    let props = TitleWithHistoryProps {
        can_undo,
        can_redo,
        recorder: recorder.clone(),
    };
    let dom = VirtualDom::new_with_props(TitleWithHistory, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    dom
}

fn history_button<'html>(html: &'html str, label: &str) -> &'html str {
    html.split("<button")
        .find(|piece| piece.contains(label))
        .expect("the title bar renders both history buttons")
}

#[test]
fn history_enables_only_the_side_that_has_a_step() {
    let mut dom = history_dom(true, false, &HistoryRecorder::default());
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    assert!(
        !history_button(&html, "Desfazer (Ctrl+Z)").contains(" disabled"),
        "{html}"
    );
    assert!(
        history_button(&html, "Refazer (Ctrl+Y)").contains(" disabled"),
        "{html}"
    );
}

#[test]
fn clicking_undo_and_redo_calls_their_handlers() {
    let recorder = HistoryRecorder::default();
    let mut dom = history_dom(true, true, &recorder);
    let edits = dom.rebuild_to_vec().edits;
    let buttons: Vec<ElementId> = edits
        .iter()
        .filter_map(|edit| match edit {
            Mutation::NewEventListener { name, id } if name == "click" => Some(*id),
            _ => None,
        })
        .collect();
    assert_eq!(buttons.len(), 3, "undo, redo and export: {edits:?}");
    set_event_converter(Box::new(SerializedHtmlEventConverter));
    for button in buttons {
        let click = PlatformEventData::new(Box::new(SerializedMouseData::default()));
        dom.runtime()
            .handle_event("click", Event::new(Rc::new(click), true), button);
    }
    assert_eq!((recorder.undos.get(), recorder.redos.get()), (1, 1));
}

#[component]
fn TitleWithSave(save: SaveStatus) -> Element {
    rsx! { TitleBar { save } }
}

fn render_save(save: SaveStatus) -> String {
    let mut dom = VirtualDom::new_with_props(TitleWithSave, TitleWithSaveProps { save });
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

#[test]
fn without_a_save_status_the_bar_says_nothing_about_saving() {
    assert!(!render_title().contains("title-bar__save"));
}

#[test]
fn a_pending_change_already_reads_saving_after_the_history_buttons() {
    let html = render_save(SaveStatus::Pending);
    let redo = html.find("Refazer (Ctrl+Y)").expect("redo");
    let save = html
        .find("<span class=\"title-bar__save\" role=\"status\">Salvando…</span>")
        .expect("the saving status");
    assert!(redo < save, "{html}");
}

#[test]
fn a_saved_map_reads_saved() {
    let html = render_save(SaveStatus::Saved);
    assert!(
        html.contains("<span class=\"title-bar__save\" role=\"status\">Salvo</span>"),
        "{html}"
    );
}

#[test]
fn a_failed_save_reads_not_saved_in_the_error_tone() {
    let failed = SaveStatus::Failed {
        retry: crate::state::RetryPlan {
            at: tokio::time::Instant::now(),
            after: std::time::Duration::from_secs(5),
        },
    };
    let html = render_save(failed);
    assert!(
        html.contains(
            "<span class=\"title-bar__save title-bar__save--error\" role=\"status\">Não salvo</span>"
        ),
        "{html}"
    );
}

#[test]
fn a_stopped_save_reads_stopped_in_the_error_tone() {
    let html = render_save(SaveStatus::Stopped(crate::state::StopReason::Conflict));
    assert!(
        html.contains(
            "<span class=\"title-bar__save title-bar__save--error\" role=\"status\">Salvamento parado</span>"
        ),
        "{html}"
    );
}

#[component]
fn TitleWithExport(recorder: ClickRecorder) -> Element {
    let calls = recorder.calls;
    let export = EventHandler::new(move |()| calls.set(calls.get() + 1));
    rsx! { TitleBar { export } }
}

#[test]
fn export_is_disabled_without_a_handler() {
    let html = render_title();
    let button = history_button(&html, "Exportar (Ctrl+E)");
    assert!(button.contains(" disabled"), "{html}");
    assert!(button.contains(">Exportar</button>"), "{html}");
}

#[test]
fn clicking_export_calls_its_handler() {
    let recorder = ClickRecorder::default();
    let props = TitleWithExportProps {
        recorder: recorder.clone(),
    };
    let mut dom = VirtualDom::new_with_props(TitleWithExport, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    let listeners = crate::routes::library::fixtures::dom_events::mount(&mut dom);
    let button = listeners.with_attr("aria-label", "Exportar (Ctrl+E)");
    crate::routes::library::fixtures::dom_events::mouse(&dom, "click", button);
    assert_eq!(recorder.calls.get(), 1);
    let html = dioxus_ssr::render(&dom);
    assert!(
        !history_button(&html, "Exportar (Ctrl+E)").contains(" disabled"),
        "{html}"
    );
}
