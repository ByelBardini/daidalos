//! A aba Textura do seletor de pintura: a grade do pacote inicial, as
//! texturas importadas ("Suas texturas"), o botão "Importar textura…" e a
//! escala. Escolher uma delas entrega uma [`Paint::Texture`] a `on_paint`; o
//! diálogo de arquivo e o cache vêm das portas do contexto e rodam no driver
//! de `import.rs`, nunca no componente.

mod import;
mod kits;

pub(super) use import::{image_error_text, yield_once};

use std::sync::{Arc, OnceLock};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use daidalos_core::document::{Color, ContentHash, Paint, TextureId, TextureRef, TextureScale};
use daidalos_core::texture::TextureImage;
use dioxus::prelude::*;

use self::import::ImportRow;
use crate::components::{FormMessage, FormMessageTone};
use crate::i18n::number::{format_number, natural_fraction_digits};
use crate::i18n::{MessageArg, Translator, use_translator};
use crate::services::{PackTexture, TexturePack, TextureStore};

/// A menor escala da textura, em células por ladrilho.
const SCALE_MIN: f32 = 0.25;
/// A maior escala da textura, em células por ladrilho.
const SCALE_MAX: f32 = 8.0;
/// O passo da escala no controle.
const SCALE_STEP: f32 = 0.25;
/// Quantos dígitos do hash nomeiam uma textura importada que o documento
/// guarda sem nome.
const SHORT_HASH_CHARS: usize = 8;

/// A aba aberta do seletor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PaintTab {
    Color,
    Texture,
}

impl PaintTab {
    /// A aba com que o seletor abre: Textura quando a pintura é uma textura
    /// só de uma forma; Cor com cor lisa ou com várias pinturas diferentes.
    pub(super) fn opening(paint: Option<&Paint>, mixed: bool) -> Self {
        match paint {
            Some(paint) if paint.is_texture() && !mixed => Self::Texture,
            _ => Self::Color,
        }
    }
}

/// Uma textura importada que "Suas texturas" lista.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct UploadedTexture {
    pub(super) hash: ContentHash,
    pub(super) name: String,
    pub(super) fallback: Color,
}

impl UploadedTexture {
    fn imported(image: &TextureImage, name: &str) -> Self {
        Self {
            hash: image.hash.clone(),
            name: name.to_owned(),
            fallback: image.average,
        }
    }

    /// A textura importada que `paint` usa, com o início do hash como nome
    /// (o documento só guarda o hash).
    fn of_paint(paint: &Paint) -> Option<Self> {
        let Paint::Texture {
            texture: TextureRef::Upload { hash },
            fallback,
            ..
        } = paint
        else {
            return None;
        };
        Some(Self {
            hash: hash.clone(),
            name: hash.as_str().chars().take(SHORT_HASH_CHARS).collect(),
            fallback: *fallback,
        })
    }

    fn paint(&self, scale: TextureScale) -> Paint {
        Paint::Texture {
            texture: TextureRef::Upload {
                hash: self.hash.clone(),
            },
            scale,
            fallback: self.fallback,
        }
    }
}

/// O que a barra de estilo sabe das texturas importadas enquanto está
/// montada: as importadas nesta sessão e quantas vezes o cache mudou (para
/// reavaliar a textura ausente).
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct TextureSession {
    uploads: Vec<UploadedTexture>,
    revision: u32,
}

impl TextureSession {
    fn record(&mut self, upload: UploadedTexture) {
        self.revision += 1;
        match self
            .uploads
            .iter_mut()
            .find(|known| known.hash == upload.hash)
        {
            Some(known) => *known = upload,
            None => self.uploads.push(upload),
        }
    }

    /// As importadas na sessão e, depois delas, as que as pinturas `known`
    /// (das formas) usam.
    fn listed(&self, known: &[Paint]) -> Vec<UploadedTexture> {
        let mut listed = self.uploads.clone();
        for upload in known.iter().filter_map(UploadedTexture::of_paint) {
            if !listed.iter().any(|seen| seen.hash == upload.hash) {
                listed.push(upload);
            }
        }
        listed
    }
}

/// A sessão da barra de estilo: criada por ela, achada pelos filhos.
pub(super) fn provide_texture_session() -> Signal<TextureSession> {
    use_context_provider(|| Signal::new(TextureSession::default()))
}

/// A sessão provida pela barra de estilo ou, fora dela, uma só deste
/// componente.
fn use_texture_session() -> Signal<TextureSession> {
    let shared = use_hook(try_consume_context::<Signal<TextureSession>>);
    let own = use_signal(TextureSession::default);
    shared.unwrap_or(own)
}

/// O hash da textura importada de `paint` que não está no cache deste
/// computador (`None` com cor, com textura do pacote ou com o arquivo no
/// cache). Relê quando o cache muda por uma importação.
pub(super) fn use_missing_upload(paint: Option<&Paint>) -> Option<ContentHash> {
    let store = use_hook(try_consume_context::<Arc<dyn TextureStore>>);
    let session = use_texture_session();
    let paint = paint.cloned();
    let missing = use_memo(use_reactive!(|paint| {
        let _revision = session.read().revision;
        missing_upload(paint.as_ref(), store.as_deref())
    }));
    missing()
}

fn missing_upload(paint: Option<&Paint>, store: Option<&dyn TextureStore>) -> Option<ContentHash> {
    let Some(Paint::Texture {
        texture: TextureRef::Upload { hash },
        ..
    }) = paint
    else {
        return None;
    };
    let present = store.is_some_and(|store| matches!(store.load(hash), Ok(Some(_))));
    (!present).then(|| hash.clone())
}

/// O `background` da amostra de `paint`: a cor lisa ou, na textura do pacote,
/// a miniatura sobre a cor de reserva (a importada mostra só a cor de reserva).
pub(super) fn paint_background(paint: &Paint) -> String {
    let color = paint.fallback_color().to_hex();
    let thumbnail = match paint {
        Paint::Texture {
            texture: TextureRef::Builtin { id },
            ..
        } => pack_thumbnail(id.as_str()),
        _ => None,
    };
    match thumbnail {
        Some(uri) => format!(
            "background-color: {color}; background-image: url({uri}); background-size: cover"
        ),
        None => format!("background-color: {color}"),
    }
}

fn pack_thumbnail(id: &str) -> Option<&'static str> {
    static URIS: OnceLock<Vec<String>> = OnceLock::new();
    let uris = URIS.get_or_init(|| {
        let encode = |texture: &PackTexture| {
            format!("data:image/png;base64,{}", STANDARD.encode(texture.bytes))
        };
        TexturePack::all().iter().map(encode).collect()
    });
    let index = TexturePack::all()
        .iter()
        .position(|texture| texture.id == id)?;
    uris.get(index).map(String::as_str)
}

/// A escala da pintura `paint` (a padrão quando não é textura).
fn scale_of(paint: Option<&Paint>) -> TextureScale {
    match paint {
        Some(Paint::Texture { scale, .. }) => *scale,
        _ => TextureScale::DEFAULT,
    }
}

fn pack_paint(texture: &PackTexture, scale: TextureScale) -> Option<Paint> {
    Some(Paint::Texture {
        texture: TextureRef::Builtin {
            id: TextureId::new(texture.id).ok()?,
        },
        scale,
        fallback: texture.fallback,
    })
}

fn chosen(paint: Option<&Paint>, reference: &TextureRef) -> bool {
    matches!(paint, Some(Paint::Texture { texture, .. }) if texture == reference)
}

fn with_scale(paint: &Paint, new_scale: TextureScale) -> Paint {
    match paint {
        Paint::Texture {
            texture, fallback, ..
        } => Paint::Texture {
            texture: texture.clone(),
            scale: new_scale,
            fallback: *fallback,
        },
        solid @ Paint::Solid(_) => solid.clone(),
    }
}

/// "1 célula", "2 células", "0,25 células".
fn scale_text(translator: &Translator, scale: f32) -> String {
    let value = f64::from(scale);
    if (scale - 1.0).abs() < f32::EPSILON {
        return translator.tr("texture-scale-one");
    }
    let cells = format_number(value, natural_fraction_digits(value, 2));
    translator.tr_with("texture-scale-many", &[("cells", MessageArg::from(cells))])
}

/// As abas Cor | Textura do seletor.
#[component]
pub(super) fn PaintTabs(tab: Signal<PaintTab>) -> Element {
    let translator = use_translator();
    let mut tab = tab;
    rsx! {
        div {
            class: "paint-tabs",
            role: "tablist",
            aria_label: translator.tr("editor-paint-tabs"),
            for (this, key) in [(PaintTab::Color, "editor-paint-tab-color"), (PaintTab::Texture, "editor-paint-tab-texture")] {
                button {
                    key: "{key}",
                    class: "paint-tabs__tab",
                    r#type: "button",
                    role: "tab",
                    aria_selected: (tab() == this).to_string(),
                    onclick: move |_| tab.set(this),
                    {translator.tr(key)}
                }
            }
        }
    }
}

/// O conteúdo da aba Textura. `paint` é a pintura mostrada (`None` com
/// pinturas diferentes na seleção: nenhuma textura marcada); `known` são as
/// pinturas da forma, de onde saem as texturas importadas ainda fora da lista.
#[component]
pub(super) fn TextureTab(
    paint: Option<Paint>,
    known: Vec<Paint>,
    on_paint: EventHandler<Paint>,
) -> Element {
    let translator = use_translator();
    let session = use_texture_session();
    let missing = use_missing_upload(paint.as_ref());
    let shown_and_known: Vec<Paint> = known.iter().chain(paint.as_ref()).cloned().collect();
    let kits = kits::use_kits();
    let uploads = session.read().listed_outside_kits(&shown_and_known, &kits);
    let scale = scale_of(paint.as_ref());
    rsx! {
        if let Some(hash) = missing {
            MissingNotice {
                name: kits::kit_texture_name(&kits, &hash)
                    .unwrap_or_else(|| upload_name(&uploads, &hash, &translator)),
            }
        }
        PackGrid { paint: paint.clone(), scale, on_paint }
        kits::KitSections { kits, paint: paint.clone(), scale, on_paint }
        UploadsGrid { paint: paint.clone(), uploads, scale, on_paint }
        ImportRow { scale, session, on_paint }
        if let Some(texture) = paint.filter(Paint::is_texture) {
            ScaleRow { paint: texture, on_paint }
        }
    }
}

fn upload_name(uploads: &[UploadedTexture], hash: &ContentHash, translator: &Translator) -> String {
    uploads
        .iter()
        .find(|upload| &upload.hash == hash)
        .map_or_else(
            || translator.tr("texture-upload-unnamed"),
            |upload| upload.name.clone(),
        )
}

#[component]
fn MissingNotice(name: String) -> Element {
    let translator = use_translator();
    let text = translator.tr_with("texture-missing", &[("name", MessageArg::from(name))]);
    rsx! { FormMessage { tone: FormMessageTone::Neutral, text } }
}

#[component]
fn PackGrid(paint: Option<Paint>, scale: TextureScale, on_paint: EventHandler<Paint>) -> Element {
    let translator = use_translator();
    rsx! {
        p { class: "texture-title", {translator.tr("texture-pack-title")} }
        div {
            class: "texture-grid",
            role: "group",
            aria_label: translator.tr("texture-pack-grid"),
            for texture in TexturePack::all() {
                PackOption { key: "{texture.id}", id: texture.id, paint: paint.clone(), scale, on_paint }
            }
        }
    }
}

#[component]
fn PackOption(
    id: &'static str,
    paint: Option<Paint>,
    scale: TextureScale,
    on_paint: EventHandler<Paint>,
) -> Element {
    let translator = use_translator();
    let found = TexturePack::find(id);
    let name = found.map_or_else(String::new, |texture| translator.tr(texture.name_key));
    let swatch = found.and_then(|texture| pack_paint(texture, scale));
    let pressed = swatch.as_ref().is_some_and(|candidate| match candidate {
        Paint::Texture { texture, .. } => chosen(paint.as_ref(), texture),
        Paint::Solid(_) => false,
    });
    rsx! {
        button {
            class: "texture-option",
            r#type: "button",
            title: "{name}",
            aria_label: "{name}",
            aria_pressed: pressed.to_string(),
            style: swatch.as_ref().map(paint_background),
            onclick: move |_| {
                if let Some(picked) = swatch.clone() {
                    on_paint.call(picked);
                }
            },
        }
    }
}

#[component]
fn UploadsGrid(
    paint: Option<Paint>,
    uploads: Vec<UploadedTexture>,
    scale: TextureScale,
    on_paint: EventHandler<Paint>,
) -> Element {
    let translator = use_translator();
    rsx! {
        p { class: "texture-title", {translator.tr("texture-uploads-title")} }
        if uploads.is_empty() {
            p { class: "texture-empty", {translator.tr("texture-uploads-empty")} }
        } else {
            div {
                class: "texture-grid",
                role: "group",
                aria_label: translator.tr("texture-uploads-grid"),
                for upload in uploads {
                    UploadOption { key: "{upload.hash.as_str()}", upload, paint: paint.clone(), scale, on_paint }
                }
            }
        }
    }
}

#[component]
fn UploadOption(
    upload: UploadedTexture,
    paint: Option<Paint>,
    scale: TextureScale,
    on_paint: EventHandler<Paint>,
) -> Element {
    let reference = TextureRef::Upload {
        hash: upload.hash.clone(),
    };
    let picked = upload.paint(scale);
    rsx! {
        button {
            class: "texture-option",
            r#type: "button",
            title: "{upload.name}",
            aria_label: "{upload.name}",
            aria_pressed: chosen(paint.as_ref(), &reference).to_string(),
            style: paint_background(&picked),
            onclick: move |_| on_paint.call(picked.clone()),
        }
    }
}

/// O controle de escala da textura: acompanha o arraste e só entrega a
/// pintura nova ao soltar.
#[component]
fn ScaleRow(paint: Paint, on_paint: EventHandler<Paint>) -> Element {
    let translator = use_translator();
    let mut dragging = use_signal(|| None::<f32>);
    let shown = dragging().unwrap_or_else(|| scale_of(Some(&paint)).get());
    let fill = (shown - SCALE_MIN) / (SCALE_MAX - SCALE_MIN) * 100.0;
    let parse = |text: String| text.parse::<f32>().ok();
    rsx! {
        div { class: "texture-scale",
            span { {translator.tr("texture-scale-label")} }
            input {
                class: "slider",
                r#type: "range",
                min: "{SCALE_MIN}",
                max: "{SCALE_MAX}",
                step: "{SCALE_STEP}",
                value: "{shown}",
                style: "--slider-fill: {fill}%",
                aria_label: translator.tr("texture-scale-label"),
                oninput: move |event: FormEvent| dragging.set(parse(event.value())),
                onchange: move |event: FormEvent| {
                    dragging.set(None);
                    if let Some(scale) = parse(event.value()).and_then(|value| TextureScale::new(value).ok()) {
                        on_paint.call(with_scale(&paint, scale));
                    }
                },
            }
            span { class: "texture-scale__value", {scale_text(&translator, shown)} }
        }
    }
}

#[cfg(test)]
mod tests;
