//! Andamento, resumo e erro da importação de um kit (telas
//! `#kits-painel-importando-salvando`, `#kits-painel-resumo` e
//! `#kits-painel-erro`), no painel Objetos e na tela Kits.

use daidalos_core::texture::TextureImageError;
use dioxus::prelude::*;

use super::TextButton;
use crate::i18n::{MessageArg, Translator, use_translator};
use crate::services::{
    KitImportError, KitStoreError, KitSummary, ManifestProblem, SkipReason, SkippedFile,
};
use crate::state::{KitDriver, KitFailure, KitImportStatus};

/// Arquivos citados pelo nome no resumo; o resto vira "e mais N".
const NAMED_SKIPS: usize = 5;

fn count_arg(count: usize) -> MessageArg {
    MessageArg::from(u32::try_from(count).unwrap_or(u32::MAX))
}

fn counted(translator: &Translator, key: &str, count: usize) -> String {
    translator.tr_with(key, &[("count", count_arg(count))])
}

/// "9 objetos · 4 texturas", sem a metade que for zero.
///
/// # Examples
///
/// ```
/// use daidalos_app::components::kit_counts;
/// use daidalos_app::i18n::Translator;
///
/// let translator = Translator::pt_br().expect("pt-BR loads");
/// assert_eq!(kit_counts(&translator, 9, 4), "9 objetos · 4 texturas");
/// assert_eq!(kit_counts(&translator, 0, 1), "1 textura");
/// ```
#[must_use]
pub fn kit_counts(translator: &Translator, objects: usize, textures: usize) -> String {
    let (objects_text, textures_text) = both_counts(translator, objects, textures);
    match (objects, textures) {
        (_, 0) => objects_text,
        (0, _) => textures_text,
        _ => translator.tr_with(
            "kits-counts",
            &[
                ("objects", MessageArg::from(objects_text)),
                ("textures", MessageArg::from(textures_text)),
            ],
        ),
    }
}

fn both_counts(translator: &Translator, objects: usize, textures: usize) -> (String, String) {
    (
        counted(translator, "kits-objects", objects),
        counted(translator, "kits-textures", textures),
    )
}

/// O que os botões do bloco pedem.
///
/// # Examples
///
/// ```
/// use daidalos_app::components::KitJobAction;
///
/// assert_ne!(KitJobAction::Cancel, KitJobAction::Dismiss);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KitJobAction {
    /// "Cancelar" a importação em andamento.
    Cancel,
    /// "Dispensar" o resumo ou o erro.
    Dismiss,
}

/// O bloco ligado à importação do app. Sem os contextos do `KitHost` (cena de
/// teste, mockup) ou sem trabalho, não desenha nada.
///
/// # Examples
///
/// ```
/// use daidalos_app::components::KitJob;
/// use dioxus::prelude::*;
///
/// let mut dom = VirtualDom::new(|| rsx! { KitJob {} });
/// dom.rebuild_in_place();
/// assert!(!dioxus_ssr::render(&dom).contains("kit-job"));
/// ```
#[component]
pub fn KitJob() -> Element {
    let status = try_use_context::<Signal<KitImportStatus>>();
    let driver = try_use_context::<KitDriver>();
    let (Some(status), Some(driver)) = (status, driver) else {
        return rsx! {};
    };
    rsx! {
        KitJobView {
            status: status(),
            on_action: move |action| match action {
                KitJobAction::Cancel => driver.cancel(),
                KitJobAction::Dismiss => driver.dismiss(),
            },
        }
    }
}

/// O bloco no estado `status`; `Idle` não desenha nada.
///
/// # Examples
///
/// ```
/// use daidalos_app::components::KitJobView;
/// use daidalos_app::i18n::Translator;
/// use daidalos_app::state::KitImportStatus;
/// use dioxus::prelude::*;
///
/// fn job() -> Element {
///     let status = KitImportStatus::Running { name: "Gelo".to_owned(), done: 1, total: 3 };
///     rsx! { KitJobView { status, on_action: |_| {} } }
/// }
/// # let mut dom = VirtualDom::new(job);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("1 de 3 imagens"));
/// ```
#[component]
pub fn KitJobView(status: KitImportStatus, on_action: EventHandler<KitJobAction>) -> Element {
    let translator = use_translator();
    match status {
        KitImportStatus::Idle => rsx! {},
        KitImportStatus::Running { name, done, total } => rsx! {
            RunningJob { name, done, total, on_action }
        },
        KitImportStatus::Done(summary) => rsx! {
            EndedJob { lines: summary_lines(&translator, &summary), on_action }
        },
        KitImportStatus::Failed(failure) => rsx! {
            EndedJob { lines: failure_lines(&translator, &failure), alert: true, on_action }
        },
    }
}

#[component]
fn RunningJob(
    name: String,
    done: usize,
    total: usize,
    on_action: EventHandler<KitJobAction>,
) -> Element {
    let translator = use_translator();
    let title = translator.tr_with("kits-job-running", &[("name", MessageArg::from(name))]);
    let listed = total > 0;
    let count = if listed {
        let args = [("done", count_arg(done)), ("total", count_arg(total))];
        translator.tr_with("kits-job-images", &args)
    } else {
        translator.tr("kits-job-reading")
    };
    rsx! {
        div { class: "kit-job", role: "status",
            p { "{title}" }
            // Sem `value` o `progress` é indeterminado: a pasta ainda está sendo listada.
            progress {
                max: listed.then(|| total.to_string()),
                value: listed.then(|| done.to_string()),
                "aria-label": translator.tr("kits-job-progress"),
            }
            div { class: "kit-job__row",
                span { class: "kit-job__count", "{count}" }
                TextButton {
                    label: translator.tr("kits-job-cancel"),
                    onclick: move |_| on_action.call(KitJobAction::Cancel),
                }
            }
        }
    }
}

/// O resumo ou o erro: a primeira linha é o que aconteceu, as outras detalham.
#[component]
fn EndedJob(
    lines: Vec<String>,
    #[props(default)] alert: bool,
    on_action: EventHandler<KitJobAction>,
) -> Element {
    let translator = use_translator();
    let (class, role) = if alert {
        ("kit-job kit-job--error", "alert")
    } else {
        ("kit-job", "status")
    };
    rsx! {
        div { class, role,
            for (index, line) in lines.into_iter().enumerate() {
                p { key: "{index}", class: (index > 0).then_some("kit-job__detail"), "{line}" }
            }
            div { class: "kit-job__row",
                span {}
                TextButton {
                    label: translator.tr("kits-job-dismiss"),
                    onclick: move |_| on_action.call(KitJobAction::Dismiss),
                }
            }
        }
    }
}

fn is_manifest_file(file: &SkippedFile) -> bool {
    file.path.eq_ignore_ascii_case("kit.json")
}

fn summary_lines(translator: &Translator, summary: &KitSummary) -> Vec<String> {
    let mut lines = vec![done_line(translator, summary)];
    if summary.reduced > 0 {
        lines.push(counted(translator, "kits-job-reduced", summary.reduced));
    }
    let images: Vec<&SkippedFile> = summary
        .skipped
        .iter()
        .filter(|file| !is_manifest_file(file))
        .collect();
    if !images.is_empty() {
        lines.push(skipped_line(translator, &images));
    }
    if let Some(problem) = &summary.manifest_problem {
        lines.push(manifest_line(translator, problem));
    } else if summary.skipped.iter().any(is_manifest_file) {
        lines.push(translator.tr("kits-manifest-unreadable"));
    }
    lines
}

fn done_line(translator: &Translator, summary: &KitSummary) -> String {
    let name = ("name", MessageArg::from(summary.name.clone()));
    let (objects, textures) = (summary.objects, summary.textures);
    if objects == 0 || textures == 0 {
        let count = MessageArg::from(kit_counts(translator, objects, textures));
        return translator.tr_with("kits-job-done-one", &[name, ("count", count)]);
    }
    let (objects, textures) = both_counts(translator, objects, textures);
    let args = [
        name,
        ("objects", MessageArg::from(objects)),
        ("textures", MessageArg::from(textures)),
    ];
    translator.tr_with("kits-job-done-both", &args)
}

fn skipped_line(translator: &Translator, files: &[&SkippedFile]) -> String {
    let named: Vec<String> = files
        .iter()
        .take(NAMED_SKIPS)
        .map(|file| skipped_file(translator, file))
        .collect();
    let mut list = named.join(", ");
    let rest = files.len().saturating_sub(NAMED_SKIPS);
    if rest > 0 {
        let args = [
            ("files", MessageArg::from(list)),
            ("count", count_arg(rest)),
        ];
        list = translator.tr_with("kits-job-skipped-more", &args);
    }
    let args = [
        ("count", count_arg(files.len())),
        ("files", MessageArg::from(list)),
    ];
    translator.tr_with("kits-job-skipped", &args)
}

fn skipped_file(translator: &Translator, file: &SkippedFile) -> String {
    let name = file.path.rsplit('/').next().unwrap_or(&file.path);
    let args = [
        ("file", MessageArg::from(name)),
        (
            "reason",
            MessageArg::from(skip_reason(translator, &file.reason)),
        ),
    ];
    translator.tr_with("kits-job-skipped-file", &args)
}

fn skip_reason(translator: &Translator, reason: &SkipReason) -> String {
    let pixels = |key: &str, width: u32, height: u32| {
        let args = [
            ("width", MessageArg::from(width)),
            ("height", MessageArg::from(height)),
        ];
        translator.tr_with(key, &args)
    };
    let key = match reason {
        SkipReason::SourceTooLarge { width, height } => {
            return pixels("kits-skip-source-too-large", *width, *height);
        }
        SkipReason::Unplaceable { width, height } => {
            return pixels("kits-skip-unplaceable", *width, *height);
        }
        SkipReason::Unreadable { .. } => "kits-skip-unreadable",
        SkipReason::Image(error) => image_reason_key(error),
    };
    translator.tr(key)
}

/// O app não depende do tipo do erro de imagem do core além destes grupos.
const fn image_reason_key(error: &TextureImageError) -> &'static str {
    match error {
        TextureImageError::UnsupportedFormat => "kits-skip-unsupported",
        TextureImageError::Empty { .. } => "kits-skip-empty",
        TextureImageError::TooManyBytes { .. } | TextureImageError::TooLarge { .. } => {
            "kits-skip-too-large"
        }
        TextureImageError::Decode { .. } | TextureImageError::Hash(_) => "kits-skip-corrupt",
    }
}

fn manifest_line(translator: &Translator, problem: &ManifestProblem) -> String {
    let field = |key: &str, at: &str| translator.tr_with(key, &[("field", MessageArg::from(at))]);
    let reason = match problem {
        ManifestProblem::Json { line, .. } => {
            let line = [("line", count_arg(*line))];
            return translator.tr_with("kits-manifest-json", &line);
        }
        // Texto, não número: o valor é citado como está no arquivo, sem milhar.
        ManifestProblem::PixelsPerCell { value } => {
            let value = [("value", MessageArg::from(value.to_string()))];
            translator.tr_with("kits-manifest-pixels", &value)
        }
        ManifestProblem::Name { at, .. } => field("kits-manifest-name", at),
        ManifestProblem::Cells { at, .. } => field("kits-manifest-cells", at),
        ManifestProblem::Color { at, .. } => field("kits-manifest-color", at),
        ManifestProblem::Radius { at, .. } => field("kits-manifest-radius", at),
        ManifestProblem::Tag { at, .. } => field("kits-manifest-tag", at),
        ManifestProblem::TooManyTags { at, .. } => field("kits-manifest-tags", at),
    };
    translator.tr_with(
        "kits-manifest-refused",
        &[("reason", MessageArg::from(reason))],
    )
}

fn failure_lines(translator: &Translator, failure: &KitFailure) -> Vec<String> {
    let KitFailure::Import(error) = failure else {
        return pair(translator, "kits-failed-interrupted");
    };
    match error {
        KitImportError::NoImages { folder } => {
            let folder = [("folder", MessageArg::from(folder.clone()))];
            vec![
                translator.tr_with("kits-failed-no-images", &folder),
                translator.tr("kits-failed-no-images-detail"),
            ]
        }
        KitImportError::TooManyImages { count, limit } => {
            let args = [("count", count_arg(*count)), ("limit", count_arg(*limit))];
            vec![
                translator.tr_with("kits-failed-too-many", &args),
                translator.tr("kits-failed-too-many-detail"),
            ]
        }
        KitImportError::Folder(_) => pair(translator, "kits-failed-folder"),
        KitImportError::Index(KitStoreError::CorruptIndex { .. }) => {
            pair(translator, "kits-failed-index-corrupt")
        }
        KitImportError::Index(KitStoreError::Storage { .. }) => vec![
            translator.tr("kits-failed-index-storage"),
            translator.tr("kits-failed-disk-detail"),
        ],
        KitImportError::ImageStore { .. } => pair(translator, "kits-failed-disk"),
        // O driver leva o cancelamento a `Idle`; ele não chega aqui.
        KitImportError::Cancelled => pair(translator, "kits-failed-interrupted"),
    }
}

fn pair(translator: &Translator, key: &str) -> Vec<String> {
    vec![translator.tr(key), translator.tr(&format!("{key}-detail"))]
}

#[cfg(test)]
mod tests;
