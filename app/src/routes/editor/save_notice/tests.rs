use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use dioxus::core::{ElementId, Mutation};
use dioxus::html::{
    PlatformEventData, SerializedHtmlEventConverter, SerializedMouseData, set_event_converter,
};
use tokio::time::Instant;

use super::*;
use crate::state::RetryPlan;

/// Os botões apertados, na ordem.
#[derive(Clone, Default)]
struct ActionLog(Rc<RefCell<Vec<NoticeAction>>>);

impl PartialEq for ActionLog {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[component]
fn Notice(status: SaveStatus, log: ActionLog) -> Element {
    rsx! { SaveNotice { status, on_action: move |action| log.0.borrow_mut().push(action) } }
}

fn notice_dom(status: SaveStatus, log: &ActionLog) -> VirtualDom {
    let props = NoticeProps {
        status,
        log: log.clone(),
    };
    let dom = VirtualDom::new_with_props(Notice, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    dom
}

fn render(status: SaveStatus) -> String {
    let mut dom = notice_dom(status, &ActionLog::default());
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

fn failed(reason: FailReason, after_secs: Option<u64>) -> SaveStatus {
    let retry = after_secs.map(|secs| RetryPlan {
        at: Instant::now(),
        after: Duration::from_secs(secs),
    });
    SaveStatus::Failed { retry, reason }
}

/// Clica no único botão do aviso.
fn click_the_button(status: SaveStatus) -> Vec<NoticeAction> {
    let log = ActionLog::default();
    let mut dom = notice_dom(status, &log);
    let edits = dom.rebuild_to_vec().edits;
    let button: ElementId = edits
        .iter()
        .find_map(|edit| match edit {
            Mutation::NewEventListener { name, id } if name == "click" => Some(*id),
            _ => None,
        })
        .expect("the notice has a button");
    set_event_converter(Box::new(SerializedHtmlEventConverter));
    let click = PlatformEventData::new(Box::new(SerializedMouseData::default()));
    dom.runtime()
        .handle_event("click", Event::new(Rc::new(click), true), button);
    log.0.borrow().clone()
}

#[test]
fn saved_pending_and_saving_show_no_notice() {
    for status in [SaveStatus::Saved, SaveStatus::Pending, SaveStatus::Saving] {
        assert!(!render(status).contains("editor-notice"), "{status:?}");
    }
}

#[test]
fn a_server_failure_says_when_it_tries_again_and_offers_to_try_now() {
    let html = render(failed(FailReason::Server, Some(30)));
    assert!(html.contains("class=\"editor-notice\""), "{html}");
    assert!(
        html.contains(
            "Não foi possível salvar: o servidor não respondeu. Tentamos de novo em 30 s; não feche o app até salvar."
        ),
        "{html}"
    );
    assert!(html.contains("role=\"alert\""), "{html}");
    assert!(html.contains("secondary-button--small"), "{html}");
    assert!(html.contains(">Tentar agora<"), "{html}");
}

#[test]
fn offline_says_the_changes_live_only_in_this_app() {
    let html = render(failed(FailReason::Offline, Some(5)));
    assert!(
        html.contains("Sem conexão com o servidor. As mudanças seguem só neste app aberto até a conexão voltar; não feche o app."),
        "{html}"
    );
    assert!(html.contains(">Tentar agora<"), "{html}");
}

#[test]
fn too_large_asks_to_undo_and_has_no_button() {
    let html = render(failed(FailReason::TooLarge, None));
    assert!(
        html.contains("O mapa passou do limite de 8 MB do servidor. Desfaça as últimas mudanças para salvar de novo."),
        "{html}"
    );
    assert!(!html.contains("<button"), "{html}");
}

#[test]
fn a_conflict_explains_and_offers_to_reload() {
    let html = render(SaveStatus::Stopped(StopReason::Conflict));
    assert!(
        html.contains("Este mapa mudou em outro computador. O salvamento parou para não apagar o que foi feito lá; recarregue para continuar (as mudanças daqui se perdem)."),
        "{html}"
    );
    assert!(html.contains(">Recarregar o mapa<"), "{html}");
}

#[test]
fn a_gone_map_offers_the_way_back() {
    let html = render(SaveStatus::Stopped(StopReason::Gone));
    assert!(
        html.contains(
            "Este mapa não está mais aqui. Ele foi apagado ou movido para a lixeira em outro lugar."
        ),
        "{html}"
    );
    assert!(html.contains(">Voltar à biblioteca<"), "{html}");
}

#[test]
fn each_button_sends_its_action() {
    assert_eq!(
        click_the_button(failed(FailReason::Offline, Some(5))),
        vec![NoticeAction::Retry]
    );
    assert_eq!(
        click_the_button(SaveStatus::Stopped(StopReason::Conflict)),
        vec![NoticeAction::Reload]
    );
    assert_eq!(
        click_the_button(SaveStatus::Stopped(StopReason::Gone)),
        vec![NoticeAction::Back]
    );
}

#[component]
fn Leave() -> Element {
    rsx! { LeaveDialog { map_name: "Cripta do Rei Afogado", on_stay: |()| {}, on_leave: |()| {} } }
}

#[test]
fn the_leave_dialog_names_the_map_and_puts_stay_first() {
    let mut dom = VirtualDom::new(Leave);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("role=\"alertdialog\""), "{html}");
    assert!(html.contains(">Sair sem salvar?</h2>"), "{html}");
    assert!(
        html.contains("As últimas mudanças em “Cripta do Rei Afogado” não chegaram ao servidor. Se sair agora, elas se perdem."),
        "{html}"
    );
    let stay = html.find(">Ficar no mapa<").expect("stay");
    let leave = html.find(">Sair sem salvar</button>").expect("leave");
    assert!(stay < leave, "{html}");
    assert!(html.contains("primary-button--destructive"), "{html}");
}

#[test]
fn refused_vertex_drag_quotes_the_door_and_both_lengths() {
    let translator = Translator::pt_br().expect("pt-BR loads");
    let refusal = VertexRefusal::DoesNotFit {
        kind: OpeningKind::Door,
        needed: 1.0,
        length: 0.5,
    };
    let text = vertex_refusal_text(&translator, refusal);
    let plain: String = text
        .chars()
        .filter(|symbol| !matches!(symbol, '\u{2068}' | '\u{2069}'))
        .collect();
    assert_eq!(
        plain,
        "Esse ponto não vai até lá: a porta precisa de 1 célula no segmento e ficaria com 0,5."
    );
}
