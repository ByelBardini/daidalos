use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use daidalos_core::export::ImageFormat;

use super::*;
use crate::editor::export_options::{ExportForm, ExportMemory};
use crate::i18n::Translator;
use crate::i18n::recording::RecordingSubscriber;
use crate::routes::library::fixtures::dom_events::{mount, mouse};
use crate::services::{RecordingFileRevealer, SaveKind};
use crate::state::{ExportFailure, ExportRequest};

#[derive(Clone, Default)]
struct ActionLog(Rc<RefCell<Vec<ExportStripAction>>>);

impl PartialEq for ActionLog {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[component]
fn Logged(log: ActionLog, status: ExportStatus) -> Element {
    let heard = log.0.clone();
    rsx! {
        ExportStripView { status, on_action: move |action| heard.borrow_mut().push(action) }
    }
}

fn strip(status: ExportStatus) -> (VirtualDom, ActionLog) {
    let log = ActionLog::default();
    let props = LoggedProps {
        log: log.clone(),
        status,
    };
    let dom = VirtualDom::new_with_props(Logged, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    (dom, log)
}

/// O HTML da faixa; falha se alguma chave do Fluent faltou.
fn render(status: ExportStatus) -> String {
    let (html, events) = RecordingSubscriber::capture(|| {
        let (mut dom, _) = strip(status);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    });
    let warned = events
        .iter()
        .any(|line| line.starts_with("WARN") || line.starts_with("ERROR"));
    assert!(!warned, "{events:?}");
    html
}

/// O que se ouve ao clicar em todos os botões da faixa.
fn actions_of(status: ExportStatus) -> Vec<ExportStripAction> {
    let (mut dom, log) = strip(status);
    for button in mount(&mut dom).of("click") {
        mouse(&dom, "click", button);
    }
    log.0.take()
}

fn running() -> ExportStatus {
    ExportStatus::Running {
        file_name: "Cripta.png".to_owned(),
        percent: 42,
    }
}

fn done(missing_objects: u32) -> ExportStatus {
    ExportStatus::Done {
        path: PathBuf::from("saida/Cripta.png"),
        file_name: "Cripta.png".to_owned(),
        missing_objects,
    }
}

fn failed(reason: ExportFailure) -> ExportStatus {
    let map = crate::editor::export_options::fixtures::room_map(4, 3);
    let options = ExportForm::new(&map, ExportMemory::default())
        .options(&map)
        .expect("the room can be exported");
    ExportStatus::Failed {
        file_name: "Cripta.png".to_owned(),
        reason,
        request: Arc::new(ExportRequest {
            kind: SaveKind::Image(ImageFormat::Png),
            destination: Path::new("saida/Cripta.png").to_owned(),
            document: map,
            options,
        }),
    }
}

#[test]
fn idle_draws_nothing() {
    assert!(!render(ExportStatus::Idle).contains("job-strip"));
}

#[test]
fn running_shows_the_file_the_bar_and_cancel() {
    let html = render(running());
    for expected in [
        "role=\"status\"",
        "Exportando Cripta.png…",
        "role=\"progressbar\"",
        "aria-valuenow=\"42\"",
        "width: 42%",
        "42 %",
        ">Cancelar</button>",
    ] {
        assert!(html.contains(expected), "{expected}: {html}");
    }
    assert_eq!(actions_of(running()), [ExportStripAction::Cancel]);
}

#[test]
fn done_offers_to_show_the_file_and_to_close() {
    let html = render(done(0));
    assert!(html.contains(">Cripta.png exportado.<"), "{html}");
    assert!(html.contains(">Mostrar na pasta</button>"), "{html}");
    assert!(html.contains(">Fechar</button>"), "{html}");
    let actions = actions_of(done(0));
    assert_eq!(actions.len(), 2, "{actions:?}");
    let reveal = ExportStripAction::Reveal(PathBuf::from("saida/Cripta.png"));
    assert!(actions.contains(&reveal), "{actions:?}");
    assert!(actions.contains(&ExportStripAction::Dismiss), "{actions:?}");
}

#[test]
fn done_counts_the_objects_left_out() {
    let one = render(done(1));
    assert!(
        one.contains("Cripta.png exportado. 1 objeto sem imagem ficou de fora."),
        "{one}"
    );
    let three = render(done(3));
    assert!(
        three.contains("Cripta.png exportado. 3 objetos sem imagem ficaram de fora."),
        "{three}"
    );
}

#[test]
fn each_failure_says_why() {
    let cases = [
        (ExportFailure::DiskFull, "não há espaço no disco"),
        (
            ExportFailure::Denied,
            "sem permissão para gravar nessa pasta",
        ),
        (
            ExportFailure::OutOfMemory,
            "faltou memória; reduza os pixels por célula",
        ),
        (ExportFailure::Other, "erro inesperado ao gerar a imagem"),
    ];
    for (reason, text) in cases {
        let html = render(failed(reason));
        let sentence = format!("Não deu para salvar Cripta.png: {text}.");
        assert!(html.contains(&sentence), "{sentence}: {html}");
        assert!(html.contains("role=\"alert\""), "{html}");
    }
}

#[test]
fn failed_offers_to_try_again_and_to_close() {
    let status = failed(ExportFailure::Other);
    let html = render(status.clone());
    assert!(html.contains(">Tentar de novo</button>"), "{html}");
    let actions = actions_of(status);
    assert_eq!(actions.len(), 2, "{actions:?}");
    assert!(actions.contains(&ExportStripAction::Retry), "{actions:?}");
    assert!(actions.contains(&ExportStripAction::Dismiss), "{actions:?}");
}

#[test]
fn without_the_export_host_the_wired_strip_draws_nothing() {
    let mut dom = VirtualDom::new(|| rsx! { ExportStrip {} });
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    dom.rebuild_in_place();
    assert!(!dioxus_ssr::render(&dom).contains("job-strip"));
}

#[test]
fn show_in_folder_asks_the_revealer_for_the_saved_file() {
    let revealer = RecordingFileRevealer::default();
    let reveal = ExportStripAction::Reveal(PathBuf::from("saida/Cripta.png"));
    act(&reveal, None, Some(&revealer));
    assert_eq!(revealer.revealed(), [PathBuf::from("saida/Cripta.png")]);
}
