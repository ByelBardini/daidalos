//! O que existe para usar, juntando o pacote embutido, os importados e os kits.

use daidalos_core::document::{
    ContentHash, LightSource, ObjectRef, ObjectSize, OpeningSprite, TextureRef,
};
use daidalos_core::library::TagName;
use serde_json::{Value, json};

use crate::i18n::Translator;
use crate::mcp::McpPorts;
use crate::mcp::failure::ToolFailure;
use crate::services::{
    AssetTags, Kit, ObjectPack, ObjectTheme, OpeningPack, PackObject, TexturePack, UploadedObject,
};

/// Um objeto do catálogo, com o que o documento precisa para usá-lo.
pub(in crate::mcp) struct ObjectEntry {
    pub(in crate::mcp) asset: ObjectRef,
    pub(in crate::mcp) name: String,
    pub(in crate::mcp) size: ObjectSize,
    pub(in crate::mcp) light: Option<LightSource>,
    pub(in crate::mcp) blocks_light: bool,
    pub(in crate::mcp) theme: Option<ObjectTheme>,
    pub(in crate::mcp) kit: Option<String>,
    group: Option<String>,
    pub(in crate::mcp) tags: Vec<TagName>,
    source: &'static str,
}

impl ObjectEntry {
    /// O id do set ou o hash: como o modelo se refere ao objeto.
    pub(in crate::mcp) fn key(&self) -> String {
        match &self.asset {
            ObjectRef::Builtin { id } => id.as_str().to_owned(),
            ObjectRef::Upload { hash } => hash.as_str().to_owned(),
        }
    }

    pub(super) fn view(&self) -> Value {
        let mut view = json!({
            "name": self.name,
            "size": [self.size.width(), self.size.height()],
            "tags": self.tags,
            "blocks_light": self.blocks_light,
            "has_light": self.light.is_some(),
            "source": self.source,
        });
        let key = match self.asset {
            ObjectRef::Builtin { .. } => "id",
            ObjectRef::Upload { .. } => "hash",
        };
        view[key] = json!(self.key());
        if let Some(theme) = self.theme {
            view["theme"] = json!(format!("{theme:?}").to_lowercase());
        }
        add_kit(&mut view, self.kit.as_deref(), self.group.as_deref());
        view
    }
}

/// Uma textura do catálogo: do pacote ou de um kit.
pub(super) struct TextureEntry {
    texture: TextureRef,
    pub(super) name: String,
    pub(super) kit: Option<String>,
    group: Option<String>,
}

impl TextureEntry {
    pub(super) fn key(&self) -> String {
        match &self.texture {
            TextureRef::Builtin { id } => id.as_str().to_owned(),
            TextureRef::Upload { hash } => hash.as_str().to_owned(),
        }
    }

    pub(super) fn view(&self) -> Value {
        let mut view = json!({ "name": self.name });
        let (key, source) = match self.texture {
            TextureRef::Builtin { .. } => ("id", "pack"),
            TextureRef::Upload { .. } => ("hash", "kit"),
        };
        view[key] = json!(self.key());
        view["source"] = json!(source);
        add_kit(&mut view, self.kit.as_deref(), self.group.as_deref());
        view
    }
}

fn add_kit(view: &mut Value, kit: Option<&str>, group: Option<&str>) {
    if let Some(kit) = kit {
        view["kit"] = json!(kit);
    }
    if let Some(group) = group {
        view["group"] = json!(group);
    }
}

fn failed(error: impl std::fmt::Display) -> ToolFailure {
    ToolFailure::new(error.to_string())
}

fn pack_entry(object: &PackObject) -> Option<ObjectEntry> {
    let id = daidalos_core::document::ObjectAssetId::new(object.id).ok()?;
    Some(ObjectEntry {
        asset: ObjectRef::Builtin { id },
        name: object.id.to_owned(),
        size: object.size(),
        light: object.light(),
        blocks_light: object.blocks_light(),
        theme: Some(object.theme),
        kit: None,
        group: None,
        tags: Vec::new(),
        source: "pack",
    })
}

fn imported_entry(object: UploadedObject) -> ObjectEntry {
    ObjectEntry {
        asset: ObjectRef::Upload { hash: object.hash },
        name: object.name,
        size: object.size,
        light: None,
        blocks_light: false,
        theme: None,
        kit: None,
        group: None,
        tags: Vec::new(),
        source: "imported",
    }
}

fn kit_entries(kit: &Kit) -> impl Iterator<Item = ObjectEntry> {
    kit.objects.iter().map(|object| ObjectEntry {
        asset: ObjectRef::Upload {
            hash: object.hash.clone(),
        },
        name: object.name.clone(),
        size: object.size,
        light: object.light,
        blocks_light: object.blocks_light,
        theme: None,
        kit: Some(kit.name.clone()),
        group: object.group.clone(),
        tags: Vec::new(),
        source: "kit",
    })
}

fn tagged(mut entries: Vec<ObjectEntry>, tags: &AssetTags, kits: &[Kit]) -> Vec<ObjectEntry> {
    for entry in &mut entries {
        entry.tags = tags.effective(&entry.asset, kits).to_vec();
    }
    entries
}

/// Os objetos do set, os importados e os dos kits, com as tags que valem.
pub(in crate::mcp) fn object_entries(ports: &McpPorts) -> Result<Vec<ObjectEntry>, ToolFailure> {
    let kits = ports.stores.kits.list().map_err(failed)?;
    let imported = ports.stores.objects.list().map_err(failed)?;
    let tags = ports.stores.tags.all().map_err(failed)?;
    let mut entries: Vec<ObjectEntry> = ObjectPack::all().iter().filter_map(pack_entry).collect();
    entries.extend(imported.into_iter().map(imported_entry));
    entries.extend(kits.iter().flat_map(kit_entries));
    Ok(tagged(entries, &tags, &kits))
}

fn pack_textures() -> Vec<TextureEntry> {
    let translator = Translator::pt_br().ok();
    let entry = |id: &str, name_key: &str| {
        let name = translator
            .as_ref()
            .map(|translator| translator.tr(name_key));
        Some(TextureEntry {
            texture: TextureRef::Builtin {
                id: daidalos_core::document::TextureId::new(id).ok()?,
            },
            name: name.unwrap_or_else(|| id.to_owned()),
            kit: None,
            group: None,
        })
    };
    let pack = TexturePack::all().iter();
    pack.filter_map(|texture| entry(texture.id, texture.name_key))
        .collect()
}

/// As texturas do pacote e dos kits; a avulsa não é listada, como no app.
pub(super) fn texture_entries(ports: &McpPorts) -> Result<Vec<TextureEntry>, ToolFailure> {
    let kits = ports.stores.kits.list().map_err(failed)?;
    let mut entries = pack_textures();
    for kit in &kits {
        entries.extend(kit.textures.iter().map(|texture| TextureEntry {
            texture: TextureRef::Upload {
                hash: texture.hash.clone(),
            },
            name: texture.name.clone(),
            kit: Some(kit.name.clone()),
            group: texture.group.clone(),
        }));
    }
    Ok(entries)
}

fn sprite_named(id: &str) -> Option<OpeningSprite> {
    let sprites = OpeningPack::all().iter().copied();
    sprites
        .into_iter()
        .find(|sprite| json!(sprite).as_str() == Some(id))
}

/// Os bytes guardados sob o hash, seja objeto ou textura.
fn stored(ports: &McpPorts, id: &str) -> Result<Option<Vec<u8>>, ToolFailure> {
    let Ok(hash) = ContentHash::from_hex(id) else {
        return Ok(None);
    };
    if let Some(bytes) = ports.stores.objects.load(&hash).map_err(failed)? {
        return Ok(Some(bytes));
    }
    ports.stores.textures.load(&hash).map_err(failed)
}

/// O nome que o catálogo dá ao hash; a imagem avulsa fica com o começo dele.
fn label_of(ports: &McpPorts, id: &str) -> Result<String, ToolFailure> {
    let objects = object_entries(ports)?.into_iter();
    let textures = texture_entries(ports)?.into_iter();
    let mut names = objects
        .map(|entry| (entry.key(), entry.name))
        .chain(textures.map(|entry| (entry.key(), entry.name)));
    let found = names.find(|(key, _)| key == id);
    Ok(found.map_or_else(|| id.chars().take(8).collect(), |(_, name)| name))
}

/// O rótulo e a imagem de um id do catálogo.
pub(super) fn picture(ports: &McpPorts, id: &str) -> Result<(String, Vec<u8>), ToolFailure> {
    if let Some(object) = ObjectPack::find(id) {
        return Ok((id.to_owned(), object.bytes.to_vec()));
    }
    if let Some(texture) = TexturePack::find(id) {
        return Ok((label_of(ports, id)?, texture.bytes.to_vec()));
    }
    if let Some(sprite) = sprite_named(id) {
        return Ok((id.to_owned(), OpeningPack::bytes(sprite).to_vec()));
    }
    let Some(bytes) = stored(ports, id)? else {
        let reason = "not found, expected an id or hash from list_catalog";
        return Err(ToolFailure::invalid("id", &id, &reason));
    };
    Ok((label_of(ports, id)?, bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::test_support::TestMcp;

    #[tokio::test]
    async fn a_hash_nobody_stored_is_refused_and_a_loose_one_gets_a_short_label() {
        let mcp = TestMcp::new().await;
        let unknown = "ab".repeat(32);
        assert!(picture(&mcp.ports, &unknown).is_err());
        let bytes = ObjectPack::all()[0].bytes;
        let image = mcp.ports.stores.textures.import(bytes).unwrap();
        let (label, found) = picture(&mcp.ports, image.hash.as_str()).unwrap();
        assert_eq!(label, image.hash.as_str()[..8]);
        assert_eq!(found, bytes);
    }

    #[tokio::test]
    async fn every_pack_object_and_texture_becomes_an_entry() {
        let mcp = TestMcp::new().await;
        let objects = object_entries(&mcp.ports).unwrap();
        assert_eq!(objects.len(), ObjectPack::all().len());
        let textures = texture_entries(&mcp.ports).unwrap();
        assert_eq!(textures.len(), TexturePack::all().len());
    }
}
