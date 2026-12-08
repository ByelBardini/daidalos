//! A importação de texturas da aba Textura: o diálogo de arquivo e o cache
//! (portas do contexto) rodam aqui, no driver [`use_texture_import`]; o botão
//! "Importar textura…" só mostra o estado.

use std::sync::Arc;
use std::task::Poll;

use daidalos_core::document::{Paint, TextureScale};
use daidalos_core::texture::{MAX_TEXTURE_SIDE, TextureImageError};
use dioxus::prelude::*;

use super::{TextureSession, UploadedTexture};
use crate::components::{FormMessage, FormMessageTone};
use crate::i18n::number::format_number;
use crate::i18n::{MessageArg, Translator, use_translator};
use crate::services::{PickedTexture, TextureFilePicker, TextureStore, TextureStoreError};

/// Em que ponto a importação está.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ImportPhase {
    Idle,
    Importing,
    Failed(String),
}

/// O que um diálogo de importação resultou.
#[derive(Debug, Clone, PartialEq)]
enum ImportOutcome {
    Imported(UploadedTexture),
    Cancelled,
    Failed(String),
}

/// Abre o diálogo, valida e guarda o arquivo escolhido; cada falha vira o
/// texto da tela (o motivo técnico vai para o log).
fn import_outcome(
    picker: Option<&dyn TextureFilePicker>,
    store: Option<&dyn TextureStore>,
    translator: &Translator,
) -> ImportOutcome {
    let (Some(picker), Some(store)) = (picker, store) else {
        return ImportOutcome::Failed(translator.tr("texture-error-store"));
    };
    match picker.pick() {
        Ok(PickedTexture::Picked { bytes, name }) => stored(store, &bytes, &name, translator),
        Ok(PickedTexture::Cancelled) => ImportOutcome::Cancelled,
        Err(error) => {
            tracing::warn!(%error, "texture file could not be read");
            ImportOutcome::Failed(translator.tr("texture-error-read"))
        }
    }
}

fn stored(
    store: &dyn TextureStore,
    bytes: &[u8],
    name: &str,
    translator: &Translator,
) -> ImportOutcome {
    match store.import(bytes) {
        Ok(image) => ImportOutcome::Imported(UploadedTexture::imported(&image, name)),
        Err(error) => {
            tracing::warn!(%error, "texture import refused");
            ImportOutcome::Failed(import_error_text(translator, &error))
        }
    }
}

fn import_error_text(translator: &Translator, error: &TextureStoreError) -> String {
    match error {
        TextureStoreError::Image(image) => image_error_text(translator, image),
        TextureStoreError::Storage { .. } => translator.tr("texture-error-store"),
    }
}

/// O texto de uma imagem recusada, o mesmo para texturas e objetos.
pub(in crate::editor::frame) fn image_error_text(
    translator: &Translator,
    image: &TextureImageError,
) -> String {
    match image {
        TextureImageError::TooLarge { width, height } => translator.tr_with(
            "texture-error-too-large",
            &[
                ("width", MessageArg::from(width.to_string())),
                ("height", MessageArg::from(height.to_string())),
                ("max", MessageArg::from(MAX_TEXTURE_SIDE.to_string())),
            ],
        ),
        TextureImageError::TooManyBytes { len } => too_heavy_text(translator, *len),
        TextureImageError::UnsupportedFormat => translator.tr("texture-error-format"),
        _ => translator.tr("texture-error-decode"),
    }
}

fn too_heavy_text(translator: &Translator, len: usize) -> String {
    const BYTES_PER_MB: f64 = 1024.0 * 1024.0;
    let megabytes = u32::try_from(len).map_or(f64::INFINITY, f64::from) / BYTES_PER_MB;
    let size = format_number(megabytes, 1);
    translator.tr_with(
        "texture-error-too-heavy",
        &[("size", MessageArg::from(size))],
    )
}

/// Devolve o controle ao Dioxus uma vez: a tela pinta "Importando…" antes de o
/// diálogo (que bloqueia a thread) abrir.
pub(in crate::editor::frame) async fn yield_once() {
    let mut yielded = false;
    std::future::poll_fn(|context| {
        if yielded {
            return Poll::Ready(());
        }
        yielded = true;
        context.waker().wake_by_ref();
        Poll::Pending
    })
    .await;
}

/// O driver da importação: o estado e o início (com a escala em que a
/// textura nova entra). Importada, a textura vai para a sessão e é entregue a
/// `on_paint`, ficando escolhida.
fn use_texture_import(
    session: Signal<TextureSession>,
    on_paint: EventHandler<Paint>,
) -> (Signal<ImportPhase>, Callback<TextureScale>) {
    let translator = use_translator();
    let ports = use_hook(|| {
        (
            try_consume_context::<Arc<dyn TextureFilePicker>>(),
            try_consume_context::<Arc<dyn TextureStore>>(),
        )
    });
    let phase = use_signal(|| ImportPhase::Idle);
    let start = use_callback(move |scale: TextureScale| {
        let (mut phase, mut session) = (phase, session);
        phase.set(ImportPhase::Importing);
        let (picker, store, translator) = (ports.0.clone(), ports.1.clone(), translator.clone());
        spawn(async move {
            yield_once().await;
            let outcome = import_outcome(picker.as_deref(), store.as_deref(), &translator);
            phase.set(match &outcome {
                ImportOutcome::Failed(text) => ImportPhase::Failed(text.clone()),
                _ => ImportPhase::Idle,
            });
            if let ImportOutcome::Imported(upload) = outcome {
                let chosen = upload.paint(scale);
                session.write().record(upload);
                on_paint.call(chosen);
            }
        });
    });
    (phase, start)
}

#[component]
pub(super) fn ImportRow(
    scale: TextureScale,
    session: Signal<TextureSession>,
    on_paint: EventHandler<Paint>,
) -> Element {
    let (phase, start) = use_texture_import(session, on_paint);
    rsx! {
        ImportControls { phase: phase(), on_start: move |()| start.call(scale) }
    }
}

/// O botão "Importar textura…" (desabilitado enquanto importa) e, se a última
/// tentativa falhou, o aviso acima dele.
#[component]
pub(super) fn ImportControls(phase: ImportPhase, on_start: EventHandler<()>) -> Element {
    let translator = use_translator();
    let importing = phase == ImportPhase::Importing;
    let label = translator.tr(if importing {
        "texture-importing"
    } else {
        "texture-import"
    });
    rsx! {
        if let ImportPhase::Failed(text) = phase {
            FormMessage { tone: FormMessageTone::Error, text }
        }
        button {
            class: "secondary-button secondary-button--small",
            r#type: "button",
            disabled: importing,
            aria_label: "{label}",
            onclick: move |_| on_start.call(()),
            "{label}"
        }
    }
}
