//! A faixa da exportação (telas `#exportando-salvando`, `#exportado` e
//! `#exportacao-falhou-erro`), no rodapé do editor e da biblioteca.

use std::path::PathBuf;
use std::sync::Arc;

use dioxus::prelude::*;

use super::SecondaryButton;
use crate::i18n::{MessageArg, Translator, use_translator};
use crate::services::FileRevealer;
use crate::state::{ExportDriver, ExportFailure, ExportStatus};

/// O que os botões da faixa pedem.
///
/// # Examples
///
/// ```
/// use daidalos_app::components::ExportStripAction;
///
/// assert_ne!(ExportStripAction::Cancel, ExportStripAction::Dismiss);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportStripAction {
    /// "Cancelar" o trabalho em andamento.
    Cancel,
    /// "Tentar de novo" o que falhou.
    Retry,
    /// "Fechar" o que terminou.
    Dismiss,
    /// "Mostrar na pasta" o arquivo gravado.
    Reveal(PathBuf),
}

/// A faixa ligada à exportação do app. Sem os contextos do `ExportHost` (cena
/// de teste, mockup) ou sem trabalho, não desenha nada.
///
/// # Examples
///
/// ```
/// use daidalos_app::components::ExportStrip;
/// use dioxus::prelude::*;
///
/// let mut dom = VirtualDom::new(|| rsx! { ExportStrip {} });
/// dom.rebuild_in_place();
/// assert!(!dioxus_ssr::render(&dom).contains("job-strip"));
/// ```
#[component]
pub fn ExportStrip() -> Element {
    let status = try_use_context::<Signal<ExportStatus>>();
    let driver = try_use_context::<ExportDriver>();
    let revealer = try_use_context::<Arc<dyn FileRevealer>>();
    let Some(status) = status else {
        return rsx! {};
    };
    rsx! {
        ExportStripView {
            status: status(),
            on_action: move |action| act(&action, driver.as_ref(), revealer.as_deref()),
        }
    }
}

fn act(
    action: &ExportStripAction,
    driver: Option<&ExportDriver>,
    revealer: Option<&dyn FileRevealer>,
) {
    if let ExportStripAction::Reveal(path) = action {
        if let Some(Err(error)) = revealer.map(|revealer| revealer.reveal(path)) {
            tracing::warn!(%error, "exported file was not shown in its folder");
        }
        return;
    }
    let Some(driver) = driver else { return };
    match action {
        ExportStripAction::Cancel => driver.cancel(),
        ExportStripAction::Retry => driver.retry(),
        ExportStripAction::Dismiss => driver.dismiss(),
        ExportStripAction::Reveal(_) => {}
    }
}

/// A faixa no estado `status`; `Idle` não desenha nada.
///
/// # Examples
///
/// ```
/// use daidalos_app::components::ExportStripView;
/// use daidalos_app::i18n::Translator;
/// use daidalos_app::state::ExportStatus;
/// use dioxus::prelude::*;
///
/// fn strip() -> Element {
///     let status = ExportStatus::Running { file_name: "Cripta.png".to_owned(), percent: 42 };
///     rsx! { ExportStripView { status, on_action: |_| {} } }
/// }
/// # let mut dom = VirtualDom::new(strip);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Exportando Cripta.png"));
/// ```
#[component]
pub fn ExportStripView(
    status: ExportStatus,
    on_action: EventHandler<ExportStripAction>,
) -> Element {
    let translator = use_translator();
    match status {
        ExportStatus::Idle => rsx! {},
        ExportStatus::Running { file_name, percent } => rsx! {
            RunningStrip { file_name, percent, on_action }
        },
        ExportStatus::Done {
            path,
            file_name,
            missing_objects,
        } => rsx! {
            div { class: "job-strip", role: "status",
                span { class: "job-strip__text", {done_text(&translator, &file_name, missing_objects)} }
                span { class: "job-strip__spacer" }
                SecondaryButton {
                    label: translator.tr("export-strip-reveal"),
                    onclick: move |_| on_action.call(ExportStripAction::Reveal(path.clone())),
                }
                SecondaryButton {
                    label: translator.tr("export-strip-close"),
                    onclick: move |_| on_action.call(ExportStripAction::Dismiss),
                }
            }
        },
        ExportStatus::Failed {
            file_name, reason, ..
        } => rsx! {
            div { class: "job-strip", role: "alert",
                span { class: "job-strip__text", {failed_text(&translator, &file_name, reason)} }
                span { class: "job-strip__spacer" }
                SecondaryButton {
                    label: translator.tr("export-strip-retry"),
                    onclick: move |_| on_action.call(ExportStripAction::Retry),
                }
                SecondaryButton {
                    label: translator.tr("export-strip-close"),
                    onclick: move |_| on_action.call(ExportStripAction::Dismiss),
                }
            }
        },
    }
}

/// O andamento: nome, barra, porcentagem e "Cancelar".
#[component]
fn RunningStrip(
    file_name: String,
    percent: u8,
    on_action: EventHandler<ExportStripAction>,
) -> Element {
    let translator = use_translator();
    let file = [("file", MessageArg::from(file_name.as_str()))];
    let shown = [("percent", MessageArg::from(u32::from(percent)))];
    rsx! {
        div { class: "job-strip", role: "status",
            span { class: "job-strip__text", {translator.tr_with("export-strip-running", &file)} }
            div {
                class: "job-strip__bar",
                role: "progressbar",
                aria_label: translator.tr("export-strip-progress"),
                aria_valuenow: "{percent}",
                aria_valuemin: "0",
                aria_valuemax: "100",
                i { style: "width: {percent}%" }
            }
            span { class: "job-strip__percent", {translator.tr_with("export-strip-percent", &shown)} }
            SecondaryButton {
                label: translator.tr("export-strip-cancel"),
                onclick: move |_| on_action.call(ExportStripAction::Cancel),
            }
        }
    }
}

/// "{arquivo} exportado.", com os objetos que ficaram de fora.
fn done_text(translator: &Translator, file_name: &str, missing_objects: u32) -> String {
    let file = [("file", MessageArg::from(file_name))];
    let done = translator.tr_with("export-strip-done", &file);
    if missing_objects == 0 {
        return done;
    }
    let count = [("count", MessageArg::from(missing_objects))];
    let missing = translator.tr_with("export-strip-missing", &count);
    format!("{done} {missing}")
}

fn failed_text(translator: &Translator, file_name: &str, reason: ExportFailure) -> String {
    let key = match reason {
        ExportFailure::DiskFull => "export-strip-disk-full",
        ExportFailure::Denied => "export-strip-denied",
        ExportFailure::OutOfMemory => "export-strip-out-of-memory",
        ExportFailure::Other => "export-strip-other",
    };
    let args = [
        ("file", MessageArg::from(file_name)),
        ("reason", MessageArg::from(translator.tr(key))),
    ];
    translator.tr_with("export-strip-failed", &args)
}

#[cfg(test)]
mod tests;
