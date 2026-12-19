use daidalos_core::texture::TextureImageError;

use super::*;
use crate::i18n::recording::RecordingSubscriber;
use crate::services::KitFolderError;

#[component]
fn JobCase(status: KitImportStatus) -> Element {
    rsx! { KitJobView { status, on_action: |_| {} } }
}

/// Desenha o estado e falha se o Fluent reclamou de chave ou argumento.
fn render(status: KitImportStatus) -> String {
    let (html, events) = RecordingSubscriber::capture(|| {
        let mut dom = VirtualDom::new_with_props(JobCase, JobCaseProps { status });
        dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    });
    let events = format!("{events:?}");
    assert!(!events.contains("WARN"), "{events}");
    html
}

fn assert_has(html: &str, texts: &[&str]) {
    for text in texts {
        assert!(html.contains(text), "missing {text:?} in {html}");
    }
}

fn running(done: usize, total: usize) -> KitImportStatus {
    let name = "Navio pirata".to_owned();
    KitImportStatus::Running { name, done, total }
}

fn summary(objects: usize, textures: usize) -> KitSummary {
    KitSummary {
        name: "Navio pirata".to_owned(),
        objects,
        textures,
        ..KitSummary::default()
    }
}

fn skipped(path: &str, reason: SkipReason) -> SkippedFile {
    let path = path.to_owned();
    SkippedFile { path, reason }
}

fn corrupt() -> SkipReason {
    SkipReason::Image(TextureImageError::Decode {
        len: 8,
        reason: "truncated".to_owned(),
    })
}

fn failed(error: KitImportError) -> String {
    render(KitImportStatus::Failed(KitFailure::Import(error)))
}

#[test]
fn idle_draws_nothing() {
    assert!(!render(KitImportStatus::Idle).contains("kit-job"));
}

#[test]
fn running_shows_the_name_the_count_and_cancel() {
    let html = render(running(47, 128));
    assert_has(
        &html,
        &[
            "Importando “Navio pirata”…",
            "47 de 128 imagens",
            "Cancelar",
        ],
    );
    assert_has(&html, &["role=\"status\"", "max=\"128\"", "value=\"47\""]);
}

#[test]
fn before_the_folder_is_listed_the_bar_has_no_value() {
    let html = render(running(0, 0));
    assert_has(&html, &["Lendo a pasta…", "<progress", "Cancelar"]);
    assert!(!html.contains("value="), "{html}");
}

#[test]
fn a_single_image_is_singular() {
    assert_has(&render(running(0, 1)), &["0 de 1 imagem<"]);
}

#[test]
fn summary_with_warnings_has_the_four_lines_of_the_approved_screen() {
    let done = KitSummary {
        reduced: 5,
        skipped: vec![
            skipped("convés-popa.png", corrupt()),
            skipped("velas/mastro.png", corrupt()),
        ],
        manifest_problem: Some(ManifestProblem::Json {
            line: 14,
            detail: "trailing comma".to_owned(),
        }),
        ..summary(119, 7)
    };
    let html = render(KitImportStatus::Done(done));
    assert_has(
        &html,
        &[
            "“Navio pirata” importado: 119 objetos e 7 texturas.",
            "5 imagens eram grandes demais e foram reduzidas.",
            "2 arquivos ficaram de fora: convés-popa.png (imagem corrompida), mastro.png (imagem corrompida).",
            "O kit.json não pôde ser lido (linha 14) e foi ignorado. Os tamanhos vieram de 200 px por célula.",
            "Dispensar",
        ],
    );
    assert_eq!(html.matches("<p").count(), 4, "{html}");
}

#[test]
fn summary_without_warnings_is_the_count_alone() {
    let html = render(KitImportStatus::Done(summary(119, 7)));
    assert_eq!(html.matches("<p").count(), 1, "{html}");
}

#[test]
fn one_of_each_is_singular_and_a_zero_is_left_out() {
    let both = render(KitImportStatus::Done(summary(1, 1)));
    assert_has(&both, &["importado: 1 objeto e 1 textura."]);
    let objects = render(KitImportStatus::Done(summary(3, 0)));
    assert_has(&objects, &["importado: 3 objetos."]);
    let textures = render(KitImportStatus::Done(summary(0, 2)));
    assert_has(&textures, &["importado: 2 texturas."]);
}

#[test]
fn one_reduced_and_one_skipped_are_singular() {
    let done = KitSummary {
        reduced: 1,
        skipped: vec![skipped("a.png", corrupt())],
        ..summary(2, 2)
    };
    let html = render(KitImportStatus::Done(done));
    assert_has(
        &html,
        &[
            "1 imagem era grande demais e foi reduzida.",
            "1 arquivo ficou de fora: a.png (imagem corrompida).",
        ],
    );
}

#[test]
fn every_skip_reason_has_its_own_text() {
    let unreadable = SkipReason::Unreadable {
        reason: "locked".to_owned(),
    };
    let huge = SkipReason::SourceTooLarge {
        width: 20000,
        height: 10,
    };
    let thin = SkipReason::Unplaceable {
        width: 4000,
        height: 2,
    };
    let cases = [
        (unreadable, "não deu para ler o arquivo"),
        (huge, "20.000 × 10 px, grande demais até para reduzir"),
        (thin, "4.000 × 2 px não cabe no mapa sem deformar"),
        (
            SkipReason::Image(TextureImageError::UnsupportedFormat),
            "não é PNG, WebP nem JPG",
        ),
        (
            SkipReason::Image(TextureImageError::Empty {
                width: 0,
                height: 0,
            }),
            "imagem sem pixels",
        ),
        (
            SkipReason::Image(TextureImageError::TooManyBytes { len: 9 }),
            "imagem grande demais",
        ),
        (
            SkipReason::Image(TextureImageError::TooLarge {
                width: 9,
                height: 9,
            }),
            "imagem grande demais",
        ),
    ];
    for (reason, text) in cases {
        let done = KitSummary {
            skipped: vec![skipped("x.png", reason)],
            ..summary(1, 1)
        };
        assert_has(&render(KitImportStatus::Done(done)), &[text]);
    }
}

#[test]
fn a_long_list_of_skipped_files_names_five_and_counts_the_rest() {
    let files = (1..=7).map(|n| skipped(&format!("{n}.png"), corrupt()));
    let done = KitSummary {
        skipped: files.collect(),
        ..summary(1, 1)
    };
    let html = render(KitImportStatus::Done(done));
    assert_has(
        &html,
        &[
            "7 arquivos ficaram de fora:",
            "5.png (imagem corrompida) e mais 2.",
        ],
    );
    assert!(!html.contains("6.png"), "{html}");
}

#[test]
fn an_unreadable_kit_json_is_the_manifest_line_and_not_a_skipped_file() {
    let reason = SkipReason::Unreadable {
        reason: "locked".to_owned(),
    };
    let done = KitSummary {
        skipped: vec![skipped("Kit.json", reason)],
        ..summary(1, 1)
    };
    let html = render(KitImportStatus::Done(done));
    assert_has(&html, &["O kit.json não pôde ser lido e foi ignorado."]);
    assert!(!html.contains("ficou de fora"), "{html}");
}

#[test]
fn every_manifest_problem_has_its_own_text() {
    use daidalos_core::document::{Color, LightRadius, ObjectSize};
    let at = || "pilar.png".to_owned();
    let cells = ObjectSize::new(0.0, 1.0).expect_err("zero is out of range");
    let color = Color::from_hex("azul").expect_err("not a hex color");
    let radius = LightRadius::new(900.0).expect_err("out of range");
    let cases = [
        (
            ManifestProblem::Name {
                at: at(),
                value: String::new(),
            },
            "o nome em pilar.png precisa ter de 1 a 80",
        ),
        (
            ManifestProblem::PixelsPerCell { value: 9 },
            "px_por_celula precisa ir de 10 a 1000, e veio 9",
        ),
        (
            ManifestProblem::Cells {
                at: at(),
                source: cells,
            },
            "o tamanho em pilar.png precisa ir de 0,1 a 40",
        ),
        (
            ManifestProblem::Color {
                at: at(),
                source: color,
            },
            "a cor em pilar.png precisa estar no formato #rrggbb",
        ),
        (
            ManifestProblem::Radius {
                at: at(),
                source: radius,
            },
            "o raio da luz em pilar.png precisa ir de 0,5 a 40",
        ),
    ];
    assert_refusals(cases);
}

#[test]
fn every_tag_problem_has_its_own_text() {
    use daidalos_core::library::TagName;
    let at = || "pilar.png".to_owned();
    let source = TagName::new("").expect_err("blank tag");
    let blank = ManifestProblem::Tag {
        at: at(),
        value: String::new(),
        source,
    };
    let crowded = ManifestProblem::TooManyTags {
        at: at(),
        count: 21,
    };
    assert_refusals([
        (
            blank,
            "cada tag em pilar.png precisa ter de 1 a 40 caracteres",
        ),
        (crowded, "pilar.png aceita no máximo 20 tags"),
    ]);
}

fn assert_refusals(cases: impl IntoIterator<Item = (ManifestProblem, &'static str)>) {
    for (problem, text) in cases {
        let done = KitSummary {
            manifest_problem: Some(problem),
            ..summary(1, 1)
        };
        let html = render(KitImportStatus::Done(done));
        assert_has(&html, &["O kit.json foi ignorado: ", text]);
    }
}

#[test]
fn no_images_is_the_approved_alert() {
    let folder = "Documentos da campanha".to_owned();
    let html = failed(KitImportError::NoImages { folder });
    assert_has(
        &html,
        &[
            "role=\"alert\"",
            "kit-job kit-job--error",
            "Nenhuma imagem em “Documentos da campanha”.",
            "Um kit é uma pasta com imagens PNG, WebP ou JPG, direto nela ou em subpastas.",
            "Dispensar",
        ],
    );
}

#[test]
fn every_other_failure_has_its_own_text() {
    let path = || "x".to_owned();
    let reason = || "denied".to_owned();
    let folder = KitFolderError {
        path: path(),
        reason: reason(),
    };
    let corrupt_index = KitStoreError::CorruptIndex {
        path: path(),
        reason: reason(),
    };
    let storage = KitStoreError::Storage {
        path: path(),
        reason: reason(),
    };
    let cases = [
        (
            KitImportError::TooManyImages {
                count: 2347,
                limit: 2000,
            },
            "Essa pasta tem 2.347 imagens, e um kit vai até 2.000.",
        ),
        (
            KitImportError::Folder(folder),
            "Não deu para ler essa pasta.",
        ),
        (
            KitImportError::Index(corrupt_index),
            "O kit não foi importado, e a lista ficou como estava.",
        ),
        (
            KitImportError::Index(storage),
            "Não deu para gravar a lista de kits neste computador.",
        ),
        (
            KitImportError::ImageStore {
                path: path(),
                reason: reason(),
            },
            "Não deu para gravar as imagens do kit neste computador.",
        ),
    ];
    for (error, text) in cases {
        let html = failed(error);
        assert_has(&html, &["role=\"alert\"", text]);
        assert!(!html.contains("denied"), "{html}");
    }
    let interrupted = render(KitImportStatus::Failed(KitFailure::Interrupted));
    assert_has(
        &interrupted,
        &["A importação parou por um erro inesperado."],
    );
}
