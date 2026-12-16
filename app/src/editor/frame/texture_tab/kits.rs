//! As seções dos kits na aba Textura: uma por kit que tem texturas, lidas do
//! `Signal<KitCatalog>` do contexto. Sem o `KitHost`, não há seção nenhuma.

use daidalos_core::document::{ContentHash, Paint, TextureScale};
use dioxus::prelude::*;

use super::{TextureSession, UploadOption, UploadedTexture};
use crate::services::{Kit, KitTexture};
use crate::state::KitCatalog;

pub(super) fn use_kits() -> Vec<Kit> {
    let catalog = try_use_context::<Signal<KitCatalog>>();
    catalog.map_or_else(Vec::new, |catalog| catalog.read().kits().to_vec())
}

fn texture_of<'kits>(kits: &'kits [Kit], hash: &ContentHash) -> Option<&'kits KitTexture> {
    let mut textures = kits.iter().flat_map(|kit| &kit.textures);
    textures.find(|texture| &texture.hash == hash)
}

/// O nome que um kit dá à imagem `hash`: o documento só guarda o hash.
pub(super) fn kit_texture_name(kits: &[Kit], hash: &ContentHash) -> Option<String> {
    texture_of(kits, hash).map(|texture| texture.name.clone())
}

impl TextureSession {
    /// O que "Suas texturas" lista. A imagem de um kit só entra se foi
    /// importada à mão: usada por uma forma, ela já está na seção do kit.
    pub(super) fn listed_outside_kits(
        &self,
        known: &[Paint],
        kits: &[Kit],
    ) -> Vec<UploadedTexture> {
        let imported = |hash: &ContentHash| self.uploads.iter().any(|own| &own.hash == hash);
        let mut listed = self.listed(known);
        listed.retain(|upload| imported(&upload.hash) || texture_of(kits, &upload.hash).is_none());
        listed
    }
}

#[component]
pub(super) fn KitSections(
    kits: Vec<Kit>,
    paint: Option<Paint>,
    scale: TextureScale,
    on_paint: EventHandler<Paint>,
) -> Element {
    let with_textures = kits.into_iter().filter(|kit| !kit.textures.is_empty());
    rsx! {
        for kit in with_textures {
            KitSection { key: "{kit.name}", kit, paint: paint.clone(), scale, on_paint }
        }
    }
}

#[component]
fn KitSection(
    kit: Kit,
    paint: Option<Paint>,
    scale: TextureScale,
    on_paint: EventHandler<Paint>,
) -> Element {
    let swatches = kit.textures.into_iter().map(|texture| UploadedTexture {
        hash: texture.hash,
        name: texture.name,
        fallback: texture.average,
    });
    rsx! {
        p { class: "texture-title", "{kit.name}" }
        div {
            class: "texture-grid",
            role: "group",
            aria_label: "{kit.name}",
            for (index, upload) in swatches.enumerate() {
                UploadOption { key: "{index}-{upload.hash.as_str()}", upload, paint: paint.clone(), scale, on_paint }
            }
        }
    }
}

#[cfg(test)]
mod tests;
