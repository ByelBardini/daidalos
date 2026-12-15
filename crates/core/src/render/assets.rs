//! A porta das imagens que o desenho pede e o cache do que já foi decodificado.

use std::collections::HashMap;
use std::rc::Rc;

use super::lighting::SceneCache;
use super::paint::Mips;
use crate::document::{ObjectRef, TextureRef};
use crate::texture::decode_rgba;

/// De onde o render lê os arquivos de textura e de objeto: quem exporta já os
/// tem na memória (pacote embutido e cache dos enviados).
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{ObjectRef, TextureRef};
/// use daidalos_core::render::RenderAssets;
///
/// struct NoImages;
///
/// impl RenderAssets for NoImages {
///     fn texture(&self, _: &TextureRef) -> Option<&[u8]> {
///         None
///     }
///
///     fn object(&self, _: &ObjectRef) -> Option<&[u8]> {
///         None
///     }
/// }
/// ```
pub trait RenderAssets {
    /// Os bytes do arquivo da textura (PNG, WebP ou JPEG), se houver.
    fn texture(&self, texture: &TextureRef) -> Option<&[u8]>;

    /// Os bytes do arquivo do objeto, se houver.
    fn object(&self, object: &ObjectRef) -> Option<&[u8]>;
}

/// As imagens de uma exportação: cada textura e cada objeto são decodificados
/// uma vez só, no primeiro ladrilho que os usa.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{ObjectRef, TextureRef};
/// use daidalos_core::render::{AssetCache, RenderAssets};
///
/// struct NoImages;
///
/// impl RenderAssets for NoImages {
///     fn texture(&self, _: &TextureRef) -> Option<&[u8]> {
///         None
///     }
///
///     fn object(&self, _: &ObjectRef) -> Option<&[u8]> {
///         None
///     }
/// }
///
/// let cache = AssetCache::new(&NoImages);
/// ```
pub struct AssetCache<'a> {
    source: &'a dyn RenderAssets,
    textures: HashMap<TextureRef, Option<Rc<Mips>>>,
    images: HashMap<ObjectRef, Option<Rc<Mips>>>,
    /// A visibilidade custa caro e é a mesma em todos os ladrilhos.
    pub(super) scene: SceneCache,
}

impl<'a> AssetCache<'a> {
    /// Um cache vazio sobre `source`.
    ///
    /// # Examples
    ///
    /// Ver [`AssetCache`].
    #[must_use]
    pub fn new(source: &'a dyn RenderAssets) -> Self {
        Self {
            source,
            textures: HashMap::new(),
            images: HashMap::new(),
            scene: SceneCache::default(),
        }
    }

    /// `None` para textura ausente ou que não se decodifica.
    pub(super) fn mips(&mut self, texture: &TextureRef) -> Option<Rc<Mips>> {
        if let Some(known) = self.textures.get(texture) {
            return known.clone();
        }
        let mips = decoded(self.source.texture(texture));
        self.textures.insert(texture.clone(), mips.clone());
        mips
    }

    /// `None` para objeto sem arquivo ou com um que não se decodifica.
    pub(super) fn image(&mut self, object: &ObjectRef) -> Option<Rc<Mips>> {
        if let Some(known) = self.images.get(object) {
            return known.clone();
        }
        let mips = decoded(self.source.object(object));
        self.images.insert(object.clone(), mips.clone());
        mips
    }
}

fn decoded(bytes: Option<&[u8]>) -> Option<Rc<Mips>> {
    bytes.and_then(decode_rgba).map(Mips::of).map(Rc::new)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::document::TextureId;
    use crate::texture::png_of;

    struct CountingAssets {
        bytes: Vec<u8>,
        reads: Cell<u32>,
    }

    impl RenderAssets for CountingAssets {
        fn texture(&self, _texture: &TextureRef) -> Option<&[u8]> {
            self.reads.set(self.reads.get() + 1);
            Some(&self.bytes)
        }

        fn object(&self, _object: &ObjectRef) -> Option<&[u8]> {
            None
        }
    }

    #[test]
    fn each_texture_is_read_once_per_export() {
        let source = CountingAssets {
            bytes: png_of(1, &[[1, 2, 3, 255]]),
            reads: Cell::new(0),
        };
        let texture = TextureRef::Builtin {
            id: TextureId::new("pedra").unwrap(),
        };
        let mut cache = AssetCache::new(&source);
        assert!(cache.mips(&texture).is_some());
        assert!(cache.mips(&texture).is_some());
        assert_eq!(source.reads.get(), 1);
    }
}
