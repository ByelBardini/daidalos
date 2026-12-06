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
fn TitleWithPath(recorder: SignOutRecorder) -> Element {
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

fn path_dom(recorder: &SignOutRecorder) -> VirtualDom {
    let props = TitleWithPathProps {
        recorder: recorder.clone(),
    };
    let dom = VirtualDom::new_with_props(TitleWithPath, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    dom
}

#[test]
fn the_path_links_every_level_and_ends_on_the_map() {
    let mut dom = path_dom(&SignOutRecorder::default());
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
    let recorder = SignOutRecorder::default();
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

#[test]
fn without_an_account_there_is_no_user_nor_sign_out() {
    let html = render_title();
    assert!(!html.contains("title-bar__account"), "{html}");
    assert!(!html.contains("Sair da conta"), "{html}");
}

/// Quantas vezes o "Sair" foi chamado; o handler registrado na conta.
#[derive(Clone, Default)]
struct SignOutRecorder {
    calls: Rc<Cell<u32>>,
}

#[component]
fn SignedInTitle(username: String, recorder: SignOutRecorder) -> Element {
    let calls = recorder.calls;
    let account = TitleBarAccount {
        username,
        on_sign_out: EventHandler::new(move |()| calls.set(calls.get() + 1)),
    };
    rsx! { TitleBar { account } }
}

impl PartialEq for SignOutRecorder {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.calls, &other.calls)
    }
}

fn signed_in_dom(recorder: &SignOutRecorder) -> VirtualDom {
    let props = SignedInTitleProps {
        username: "mestre".to_owned(),
        recorder: recorder.clone(),
    };
    let dom = VirtualDom::new_with_props(SignedInTitle, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    dom
}

#[test]
fn with_an_account_shows_the_user_and_sign_out_after_the_history() {
    let mut dom = signed_in_dom(&SignOutRecorder::default());
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    let user = html
        .find("<span class=\"title-bar__user\">mestre</span>")
        .expect("the user name is shown");
    let sign_out = html
        .find("aria-label=\"Sair da conta mestre\"")
        .expect("the sign out button names the account");
    let redo = html.find("Refazer (Ctrl+Y)").expect("redo");
    assert!(redo < user && user < sign_out, "{html}");
    assert!(html.contains("class=\"title-bar__account\""), "{html}");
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
    let account = TitleBarAccount {
        username: "mestre".to_owned(),
        on_sign_out: EventHandler::new(|()| {}),
    };
    rsx! { TitleBar { account } }
}

#[test]
fn in_the_frameless_window_the_controls_close_the_bar_after_sign_out() {
    let mut dom = VirtualDom::new(TitleInWindow);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    let sign_out = html.find("Sair da conta mestre").expect("sign out");
    let close = html.find("aria-label=\"Fechar\"").expect("close");
    let drag = html.find("class=\"window-drag\"").expect("drag region");
    let undo = html.find("Desfazer (Ctrl+Z)").expect("undo");
    assert!(drag < undo && sign_out < close, "{html}");
    assert!(html.contains("aria-label=\"Minimizar\""), "{html}");
}

#[test]
fn clicking_sign_out_calls_the_account_handler_once() {
    let recorder = SignOutRecorder::default();
    let mut dom = signed_in_dom(&recorder);
    let edits = dom.rebuild_to_vec().edits;
    let clickable: Vec<ElementId> = edits
        .iter()
        .filter_map(|edit| match edit {
            Mutation::NewEventListener { name, id } if name == "click" => Some(*id),
            _ => None,
        })
        .collect();
    assert_eq!(clickable.len(), 3, "undo, redo and sign out: {edits:?}");
    set_event_converter(Box::new(SerializedHtmlEventConverter));
    // Clica em todos: só o Sair tem o handler da conta.
    for button in clickable {
        let click = PlatformEventData::new(Box::new(SerializedMouseData::default()));
        dom.runtime()
            .handle_event("click", Event::new(Rc::new(click), true), button);
    }
    assert_eq!(recorder.calls.get(), 1);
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
    assert_eq!(buttons.len(), 2, "undo and redo: {edits:?}");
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
        retry: None,
        reason: crate::state::FailReason::Offline,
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
