//! A lista dos kits: uma linha por kit, com até quatro miniaturas, a contagem e
//! o "Remover".

use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use dioxus::prelude::*;

use crate::components::kit_counts;
use crate::i18n::{MessageArg, use_translator};
use crate::services::{Kit, ObjectStore, TextureStore};
use crate::state::KitRevision;

const COVERS: usize = 4;

/// Os kits em ordem; `on_remove` leva o nome do kit da linha.
#[component]
pub(super) fn KitList(
    kits: Vec<Kit>,
    revision: KitRevision,
    on_remove: EventHandler<String>,
) -> Element {
    let translator = use_translator();
    rsx! {
        ul { class: "kit-list", "aria-label": translator.tr("kits-list-label"),
            for kit in kits {
                KitRow { key: "{kit.name}", kit, revision, on_remove }
            }
        }
    }
}

/// `revision` não é desenhada: muda a cada releitura do índice e faz a linha
/// reler as miniaturas de um kit reimportado sem mudar de conteúdo.
#[component]
fn KitRow(kit: Kit, revision: KitRevision, on_remove: EventHandler<String>) -> Element {
    let translator = use_translator();
    let objects = try_use_context::<Arc<dyn ObjectStore>>();
    let textures = try_use_context::<Arc<dyn TextureStore>>();
    let covers = cover_uris(&kit, objects.as_deref(), textures.as_deref());
    let counts = kit_counts(&translator, kit.objects.len(), kit.textures.len());
    let label = translator.tr_with(
        "kits-remove-label",
        &[("name", MessageArg::from(kit.name.clone()))],
    );
    let name = kit.name.clone();
    rsx! {
        li { class: "kit-row",
            div { class: "kit-row__covers",
                // A chave é a posição: dois arquivos idênticos têm o mesmo hash.
                for (index, uri) in covers.into_iter().enumerate() {
                    KitCover { key: "{index}", uri }
                }
            }
            div {
                p { class: "kit-row__name", {kit.name.clone()} }
                p { class: "kit-row__meta", {counts} }
            }
            button {
                class: "text-button text-button--destructive",
                r#type: "button",
                "aria-label": label,
                onclick: move |_| on_remove.call(name.clone()),
                {translator.tr("kits-remove")}
            }
        }
    }
}

/// Sem o arquivo no cache, fica só o papel.
#[component]
fn KitCover(uri: Option<String>) -> Element {
    let Some(uri) = uri else {
        return rsx! { span { class: "kit-row__cover", "aria-hidden": "true" } };
    };
    rsx! { img { class: "kit-row__cover", src: uri, alt: "" } }
}

/// As miniaturas do kit: os objetos primeiro e as texturas no que sobrar.
fn cover_uris(
    kit: &Kit,
    objects: Option<&dyn ObjectStore>,
    textures: Option<&dyn TextureStore>,
) -> Vec<Option<String>> {
    let object_bytes = kit.objects.iter().map(|object| {
        let loaded = objects?.load(&object.hash);
        loaded
            .inspect_err(|error| tracing::warn!(%error, "kit object thumbnail unreadable"))
            .ok()?
    });
    let texture_bytes = kit.textures.iter().map(|texture| {
        let loaded = textures?.load(&texture.hash);
        loaded
            .inspect_err(|error| tracing::warn!(%error, "kit texture thumbnail unreadable"))
            .ok()?
    });
    let images = object_bytes.chain(texture_bytes).take(COVERS);
    images.map(|bytes| bytes.as_deref().map(data_uri)).collect()
}

fn data_uri(bytes: &[u8]) -> String {
    // A webview reconhece JPG e WebP pelo conteúdo, não pelo tipo declarado.
    format!("data:image/png;base64,{}", STANDARD.encode(bytes))
}
