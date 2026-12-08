//! A importação de objetos: o botão, o diálogo de arquivo (o das texturas) e o
//! diálogo de nome e largura em células antes de guardar no cache.

use std::sync::Arc;

use daidalos_core::texture::check_texture_image;
use dioxus::prelude::*;

use super::super::texture_tab::{image_error_text, yield_once};
use crate::components::{
    Dialog, FormMessage, FormMessageTone, PrimaryButton, SecondaryButton, TextField,
};
use crate::i18n::number::{format_number, natural_fraction_digits};
use crate::i18n::{MessageArg, Translator, use_translator};
use crate::services::{
    MAX_UPLOAD_WIDTH, MIN_UPLOAD_WIDTH, ObjectStore, ObjectStoreError, PickedTexture,
    TextureFilePicker,
};

const PIXELS_PER_CELL_ON_IMPORT: f32 = 140.0;
const FORM_ID: &str = "import-object-form";

/// A imagem escolhida, esperando nome e largura.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Draft {
    bytes: Arc<Vec<u8>>,
    file: String,
    pixels: (u16, u16),
    name: String,
    width: String,
    error: Option<String>,
}

/// Em que ponto a importação está.
#[derive(Debug, Clone, PartialEq)]
enum ImportStep {
    Idle,
    Picking,
    Confirming(Draft),
    Refused(String),
}

/// A largura sugerida: pixels ÷ 140, com duas casas, dentro da faixa aceita.
pub(super) fn default_width(pixels: u16) -> f32 {
    let cells = (f32::from(pixels) / PIXELS_PER_CELL_ON_IMPORT * 100.0).round() / 100.0;
    cells.clamp(MIN_UPLOAD_WIDTH, MAX_UPLOAD_WIDTH)
}

fn cells_text(value: f32) -> String {
    let value = (f64::from(value) * 100.0).round() / 100.0;
    format_number(value, natural_fraction_digits(value, 2))
}

fn typed_width(text: &str) -> Option<f32> {
    text.trim().replace(',', ".").parse().ok()
}

/// Abre o diálogo de arquivo e confere a imagem; cancelar não muda nada.
fn picked_step(picker: Option<&dyn TextureFilePicker>, translator: &Translator) -> ImportStep {
    let Some(picker) = picker else {
        return ImportStep::Refused(translator.tr("object-error-store"));
    };
    match picker.pick() {
        Ok(PickedTexture::Picked { bytes, name }) => drafted(bytes, name, translator),
        Ok(PickedTexture::Cancelled) => ImportStep::Idle,
        Err(error) => {
            tracing::warn!(%error, "object file could not be read");
            ImportStep::Refused(translator.tr("texture-error-read"))
        }
    }
}

fn drafted(bytes: Vec<u8>, file: String, translator: &Translator) -> ImportStep {
    let image = match check_texture_image(&bytes) {
        Ok(image) => image,
        Err(error) => {
            tracing::warn!(%error, "object import refused");
            return ImportStep::Refused(image_error_text(translator, &error));
        }
    };
    // O core limita cada lado a 2048 px, então os dois cabem em `u16`.
    let side = |pixels: u32| u16::try_from(pixels).unwrap_or(u16::MAX);
    let pixels = (side(image.width), side(image.height));
    let stem = file
        .rsplit_once('.')
        .map_or(file.as_str(), |(stem, _)| stem);
    ImportStep::Confirming(Draft {
        name: stem.to_owned(),
        width: cells_text(default_width(pixels.0)),
        bytes: Arc::new(bytes),
        file,
        pixels,
        error: None,
    })
}

/// Guarda o rascunho; `Err` devolve o texto que fica no diálogo.
fn store_draft(
    draft: &Draft,
    store: Option<&dyn ObjectStore>,
    translator: &Translator,
) -> Result<(), String> {
    let Some(store) = store else {
        return Err(translator.tr("object-error-store"));
    };
    let width = typed_width(&draft.width).ok_or_else(|| translator.tr("object-error-width"))?;
    let stored = store.import(&draft.bytes, &draft.name, width);
    stored.map(|_| ()).map_err(|error| {
        tracing::warn!(%error, "object import refused");
        store_error_text(translator, &error)
    })
}

fn store_error_text(translator: &Translator, error: &ObjectStoreError) -> String {
    match error {
        ObjectStoreError::Image(image) => image_error_text(translator, image),
        ObjectStoreError::Size(_) => translator.tr("object-error-size"),
        ObjectStoreError::BlankName { .. } => translator.tr("object-error-name"),
        ObjectStoreError::WidthOutOfRange { .. } => translator.tr("object-error-width"),
        _ => translator.tr("object-error-store"),
    }
}

/// O driver: o passo atual e o começo da importação.
fn use_object_import() -> (Signal<ImportStep>, Callback<()>) {
    let translator = use_translator();
    let picker = use_hook(try_consume_context::<Arc<dyn TextureFilePicker>>);
    let mut step = use_signal(|| ImportStep::Idle);
    let start = use_callback(move |()| {
        step.set(ImportStep::Picking);
        let (picker, translator) = (picker.clone(), translator.clone());
        spawn(async move {
            // A tela pinta "Importando…" antes de o diálogo bloquear a thread.
            yield_once().await;
            step.set(picked_step(picker.as_deref(), &translator));
        });
    });
    (step, start)
}

/// O botão, o aviso da última recusa e, com a imagem escolhida, o diálogo.
#[component]
pub(super) fn ImportSection(on_imported: EventHandler<()>) -> Element {
    let (mut step, start) = use_object_import();
    let current = step();
    let confirming = matches!(current, ImportStep::Confirming(_));
    rsx! {
        if let ImportStep::Refused(text) = &current {
            FormMessage { tone: FormMessageTone::Error, text: text.clone() }
        }
        ImportButton {
            busy: current == ImportStep::Picking,
            disabled: confirming,
            on_start: move |()| start.call(()),
        }
        if let ImportStep::Confirming(draft) = current {
            ImportDialog {
                draft,
                on_change: move |changed| step.set(ImportStep::Confirming(changed)),
                on_close: move |()| step.set(ImportStep::Idle),
                on_stored: move |()| {
                    step.set(ImportStep::Idle);
                    on_imported.call(());
                },
            }
        }
    }
}

#[component]
pub(super) fn ImportButton(
    busy: bool,
    #[props(default)] disabled: bool,
    on_start: EventHandler<()>,
) -> Element {
    let translator = use_translator();
    let label = translator.tr(if busy {
        "object-importing"
    } else {
        "object-import"
    });
    rsx! {
        button {
            class: "secondary-button secondary-button--small",
            r#type: "button",
            disabled: busy || disabled,
            aria_label: "{label}",
            onclick: move |_| on_start.call(()),
            "{label}"
        }
    }
}

#[component]
fn ImportDialog(
    draft: Draft,
    on_change: EventHandler<Draft>,
    on_close: EventHandler<()>,
    on_stored: EventHandler<()>,
) -> Element {
    let translator = use_translator();
    let store = use_hook(try_consume_context::<Arc<dyn ObjectStore>>);
    let (submitted, texts) = (draft.clone(), translator.clone());
    let submit = move |event: FormEvent| {
        event.prevent_default();
        match store_draft(&submitted, store.as_deref(), &texts) {
            Ok(()) => on_stored.call(()),
            Err(text) => on_change.call(Draft {
                error: Some(text),
                ..submitted.clone()
            }),
        }
    };
    let (width, height) = draft.pixels;
    let description = format!("{} · {width} × {height} px", draft.file);
    rsx! {
        // As teclas digitadas aqui não são atalhos do editor.
        div { onkeydown: |event| event.stop_propagation(),
            Dialog {
                title_id: "import-object-title",
                title: translator.tr("object-import-title"),
                description,
                on_close,
                form { id: "{FORM_ID}", onsubmit: submit,
                    DraftFields { draft: draft.clone(), on_change }
                    div { class: "dialog__actions",
                        SecondaryButton {
                            label: translator.tr("object-import-cancel"),
                            onclick: move |_| on_close.call(()),
                        }
                        PrimaryButton { label: translator.tr("object-import-title"), inline: true }
                    }
                }
            }
        }
    }
}

#[component]
fn DraftFields(draft: Draft, on_change: EventHandler<Draft>) -> Element {
    let translator = use_translator();
    let (named, sized) = (draft.clone(), draft.clone());
    rsx! {
        TextField {
            id: "import-object-name",
            label: translator.tr("object-import-name"),
            value: draft.name.clone(),
            autocomplete: "off",
            oninput: move |name| on_change.call(Draft { name, error: None, ..named.clone() }),
        }
        TextField {
            id: "import-object-width",
            label: translator.tr("object-import-width"),
            value: draft.width.clone(),
            autocomplete: "off",
            oninput: move |width| on_change.call(Draft { width, error: None, ..sized.clone() }),
        }
        if let Some(text) = map_size_text(&translator, &draft) {
            p { class: "dialog__text", "{text}" }
        }
        if let Some(text) = draft.error {
            FormMessage { tone: FormMessageTone::Error, text }
        }
    }
}

/// "No mapa: 3 × 2 células", enquanto a largura digitada for um número positivo.
fn map_size_text(translator: &Translator, draft: &Draft) -> Option<String> {
    let width = typed_width(&draft.width).filter(|width| *width > 0.0)?;
    let height = width * f32::from(draft.pixels.1) / f32::from(draft.pixels.0);
    Some(translator.tr_with(
        "object-import-on-map",
        &[
            ("width", MessageArg::from(cells_text(width))),
            ("height", MessageArg::from(cells_text(height))),
        ],
    ))
}
