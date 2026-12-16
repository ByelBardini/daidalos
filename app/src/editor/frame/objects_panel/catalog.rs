//! O que o painel mostra: os temas, a busca sem acento, as miniaturas e a
//! contagem dos objetos que faltam neste computador.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use daidalos_core::document::{ContentHash, ObjectAssetId, ObjectRef};

use crate::i18n::Translator;
use crate::services::{ObjectPack, ObjectStore, ObjectTheme, PackObject, UploadedObject};

/// O que a lista "Tema" escolheu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Shelf {
    Theme(ObjectTheme),
    /// O kit com este nome.
    Kit(String),
    Uploads,
}

/// O prefixo do `value` das opções dos kits: o resto é o nome.
const KIT_VALUE_PREFIX: &str = "kit:";

impl Shelf {
    /// O `value` da opção na lista.
    pub(super) fn value(&self) -> String {
        let fixed = match self {
            Self::Theme(ObjectTheme::Dungeon) => "dungeon",
            Self::Theme(ObjectTheme::Tavern) => "tavern",
            Self::Theme(ObjectTheme::Nature) => "nature",
            Self::Theme(ObjectTheme::Camp) => "camp",
            Self::Theme(ObjectTheme::City) => "city",
            Self::Uploads => "uploads",
            Self::Kit(name) => return format!("{KIT_VALUE_PREFIX}{name}"),
        };
        fixed.to_owned()
    }

    pub(super) fn from_value(value: &str) -> Self {
        if let Some(name) = value.strip_prefix(KIT_VALUE_PREFIX) {
            return Self::Kit(name.to_owned());
        }
        let themes = ObjectTheme::ALL.map(Self::Theme);
        let found = themes.into_iter().find(|shelf| shelf.value() == value);
        found.unwrap_or(Self::Uploads)
    }

    /// O texto da opção: o do tema, o de "Seus objetos" ou o nome do kit.
    pub(super) fn label(&self, translator: &Translator) -> String {
        match self {
            Self::Theme(theme) => translator.tr(theme_key(*theme)),
            Self::Uploads => translator.tr("object-uploads-title"),
            Self::Kit(name) => name.clone(),
        }
    }
}

/// A chave Fluent do nome do tema.
pub(super) const fn theme_key(theme: ObjectTheme) -> &'static str {
    match theme {
        ObjectTheme::Dungeon => "object-theme-dungeon",
        ObjectTheme::Tavern => "object-theme-tavern",
        ObjectTheme::Nature => "object-theme-nature",
        ObjectTheme::Camp => "object-theme-camp",
        ObjectTheme::City => "object-theme-city",
    }
}

/// Minúsculas e sem os acentos do português: "Baú" vira "bau".
fn without_accents(text: &str) -> String {
    let plain = |letter: char| match letter {
        'á' | 'à' | 'â' | 'ã' => 'a',
        'é' | 'ê' => 'e',
        'í' => 'i',
        'ó' | 'ô' | 'õ' => 'o',
        'ú' | 'ü' => 'u',
        'ç' => 'c',
        other => other,
    };
    text.trim().to_lowercase().chars().map(plain).collect()
}

pub(super) fn matches_search(name: &str, query: &str) -> bool {
    without_accents(name).contains(&without_accents(query))
}

/// Os objetos do set na prateleira; com busca, os de todos os temas.
pub(super) fn pack_of(shelf: &Shelf, searching: bool) -> Vec<&'static PackObject> {
    if *shelf == Shelf::Uploads {
        return Vec::new();
    }
    let shown = |object: &&PackObject| searching || *shelf == Shelf::Theme(object.theme);
    ObjectPack::all().iter().filter(shown).collect()
}

/// A referência que o documento grava para um objeto do set.
pub(super) fn pack_ref(object: &PackObject) -> Option<ObjectRef> {
    let id = ObjectAssetId::new(object.id).ok()?;
    Some(ObjectRef::Builtin { id })
}

pub(super) fn data_uri(bytes: &[u8]) -> String {
    // A webview reconhece JPG e WebP pelo conteúdo, não pelo tipo declarado.
    format!("data:image/png;base64,{}", STANDARD.encode(bytes))
}

/// A miniatura de um objeto do set, codificada uma vez por execução.
pub(super) fn pack_thumbnail(object: &PackObject) -> &'static str {
    static URIS: OnceLock<HashMap<&str, OnceLock<String>>> = OnceLock::new();
    let uris = URIS.get_or_init(|| {
        let empty = |object: &PackObject| (object.id, OnceLock::new());
        ObjectPack::all().iter().map(empty).collect()
    });
    let slot = uris.get(object.id);
    slot.map_or("", |slot| slot.get_or_init(|| data_uri(object.bytes)))
}

/// Um objeto importado com a miniatura já lida do cache.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct UploadTile {
    pub(super) object: UploadedObject,
    pub(super) uri: Option<String>,
}

/// Os importados do cache; índice ilegível vira lista vazia e vai para o log.
pub(super) fn upload_tiles(store: Option<&dyn ObjectStore>) -> Vec<UploadTile> {
    let Some(store) = store else {
        return Vec::new();
    };
    let listed = store.list().unwrap_or_else(|error| {
        tracing::warn!(%error, "imported objects could not be listed");
        Vec::new()
    });
    let tile = |object: UploadedObject| {
        let bytes = store.load(&object.hash).ok().flatten();
        let uri = bytes.map(|bytes| data_uri(&bytes));
        UploadTile { object, uri }
    };
    listed.into_iter().map(tile).collect()
}

/// Quantos dos objetos colocados não têm imagem neste computador. `present`
/// lembra os hashes já achados, para não reler o arquivo a cada desenho.
pub(super) fn missing_count(
    placed: &[ObjectRef],
    store: Option<&dyn ObjectStore>,
    present: &mut HashSet<ContentHash>,
) -> u32 {
    let mut absent = HashSet::new();
    let mut count = 0;
    for asset in placed {
        let found = match asset {
            ObjectRef::Builtin { id } => ObjectPack::find_id(id).is_some(),
            ObjectRef::Upload { hash } => has_upload(hash, store, present, &mut absent),
        };
        count += u32::from(!found);
    }
    count
}

fn has_upload(
    hash: &ContentHash,
    store: Option<&dyn ObjectStore>,
    present: &mut HashSet<ContentHash>,
    absent: &mut HashSet<ContentHash>,
) -> bool {
    if present.contains(hash) {
        return true;
    }
    if absent.contains(hash) {
        return false;
    }
    let found = store.is_some_and(|store| matches!(store.load(hash), Ok(Some(_))));
    let known = if found { present } else { absent };
    known.insert(hash.clone());
    found
}
