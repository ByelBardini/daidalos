//! As imagens que um mapa usa, lidas antes de a exportação começar: o trabalho
//! roda em outra thread e não alcança as portas das texturas e dos objetos.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use daidalos_core::document::{
    ContentHash, Layer, MapDocument, ObjectRef, OpeningSprite, Paint, TextureRef, Wall,
};
use daidalos_core::render::RenderAssets;

use crate::services::{ObjectPack, ObjectStore, OpeningPack, TexturePack, TextureStore};

type Bytes = Cow<'static, [u8]>;

/// Os arquivos de textura e de objeto usados por um mapa, do pacote embutido e
/// do cache dos importados, e os sprites das portas e janelas dele. O que não é
/// achado fica de fora.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{InMemoryObjectStore, InMemoryTextureStore, PackRenderAssets};
/// use daidalos_core::document::{DocumentName, MapDocument};
///
/// let map = MapDocument::new(DocumentName::new("Cripta")?);
/// let textures = InMemoryTextureStore::default();
/// let assets = PackRenderAssets::load(&map, &textures, &InMemoryObjectStore::default());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Default)]
pub struct PackRenderAssets {
    textures: HashMap<TextureRef, Bytes>,
    objects: HashMap<ObjectRef, Bytes>,
    sprites: HashSet<OpeningSprite>,
}

impl PackRenderAssets {
    /// Lê o que `map` usa, em todas as camadas.
    #[must_use]
    pub fn load(map: &MapDocument, textures: &dyn TextureStore, objects: &dyn ObjectStore) -> Self {
        let mut assets = Self {
            sprites: opening_sprites(map.layers()).collect(),
            ..Self::default()
        };
        for texture in texture_refs(map.layers()) {
            if let Some(bytes) = texture_bytes(texture, textures) {
                assets.textures.insert(texture.clone(), bytes);
            }
        }
        for object in object_refs(map.layers()) {
            if let Some(bytes) = object_bytes(object, objects) {
                assets.objects.insert(object.clone(), bytes);
            }
        }
        assets
    }
}

impl RenderAssets for PackRenderAssets {
    fn texture(&self, texture: &TextureRef) -> Option<&[u8]> {
        self.textures.get(texture).map(AsRef::as_ref)
    }

    fn object(&self, object: &ObjectRef) -> Option<&[u8]> {
        self.objects.get(object).map(AsRef::as_ref)
    }

    fn opening_sprite(&self, sprite: OpeningSprite) -> Option<&[u8]> {
        self.sprites
            .contains(&sprite)
            .then(|| OpeningPack::bytes(sprite))
    }
}

/// As texturas das formas, dos contornos e das paredes (com repetição).
fn texture_refs(layers: &[Layer]) -> impl Iterator<Item = &TextureRef> {
    let shapes = layers.iter().flat_map(Layer::shapes).flat_map(|item| {
        let stroke = item.stroke().map(|stroke| &stroke.paint);
        item.fill().into_iter().chain(stroke)
    });
    let walls = layers.iter().flat_map(Layer::walls).map(Wall::paint);
    shapes.chain(walls).filter_map(|paint| match paint {
        Paint::Texture { texture, .. } => Some(texture),
        Paint::Solid(_) => None,
    })
}

/// Os sprites das portas e janelas (com repetição).
fn opening_sprites(layers: &[Layer]) -> impl Iterator<Item = OpeningSprite> {
    layers
        .iter()
        .flat_map(Layer::walls)
        .flat_map(Wall::openings)
        .map(|opening| opening.sprite)
}

fn object_refs(layers: &[Layer]) -> impl Iterator<Item = &ObjectRef> {
    layers
        .iter()
        .flat_map(Layer::objects)
        .map(|object| &object.asset)
}

fn texture_bytes(texture: &TextureRef, store: &dyn TextureStore) -> Option<Bytes> {
    match texture {
        TextureRef::Builtin { id } => {
            TexturePack::find_id(id).map(|pack| Cow::Borrowed(pack.bytes))
        }
        TextureRef::Upload { hash } => stored(store.load(hash), hash).map(Cow::Owned),
    }
}

fn object_bytes(object: &ObjectRef, store: &dyn ObjectStore) -> Option<Bytes> {
    match object {
        ObjectRef::Builtin { id } => {
            ObjectPack::find(id.as_str()).map(|pack| Cow::Borrowed(pack.bytes))
        }
        ObjectRef::Upload { hash } => stored(store.load(hash), hash).map(Cow::Owned),
    }
}

/// Cache ilegível vale como arquivo ausente, como no viewport.
fn stored<E: std::fmt::Display>(
    loaded: Result<Option<Vec<u8>>, E>,
    hash: &ContentHash,
) -> Option<Vec<u8>> {
    loaded.unwrap_or_else(|error| {
        tracing::warn!(%error, hash = hash.as_str(), "image cache unreadable; exporting without it");
        None
    })
}

#[cfg(test)]
mod tests;
