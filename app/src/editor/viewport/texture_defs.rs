//! Os padrões SVG das texturas das formas: cada textura usada na vista vira
//! um `<pattern>` em pixels de tela, ancorado na origem do mundo somada ao
//! deslocamento da textura e girado em volta dela, como na exportação; a forma
//! pinta com `url(#id)`. Textura que não está disponível pinta a cor de
//! reserva.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use daidalos_core::document::{ContentHash, Paint, Rotation, TextureOffset, TextureRef};
use daidalos_core::geometry::WorldPoint;

use crate::editor::camera::{Camera, CameraError};
use crate::services::{TexturePack, TextureStore};

/// Um `<pattern>` da vista: o ladrilho em pixels de tela e a imagem.
#[derive(Debug, Clone, PartialEq)]
pub struct PatternSvg {
    /// O id do padrão, derivado da textura, da escala, do giro e do
    /// deslocamento.
    pub id: String,
    /// A âncora na tela, x (origem do mundo mais o deslocamento): o ladrilho
    /// repete a partir dela.
    pub x: f32,
    /// A âncora na tela, y.
    pub y: f32,
    /// O lado do ladrilho, em pixels (células por ladrilho × zoom).
    pub size: f32,
    /// O giro do ladrilho em volta da âncora, em graus, no sentido horário.
    pub rotation: f32,
    /// A imagem como `data:`.
    pub href: Rc<str>,
}

/// A pintura de uma parte da forma já no atributo SVG.
#[derive(Debug, Clone, PartialEq)]
pub struct PaintSvg {
    /// `#rrggbb` ou `url(#id)`.
    pub value: String,
    /// A textura não está disponível e `value` é a cor de reserva.
    pub missing: bool,
}

/// Imagens já codificadas em `data:`, guardadas entre os redesenhos da vista
/// (o arquivo é imutável pelo hash; só o que existe entra).
#[derive(Debug, Default, Clone)]
pub struct TextureDataCache {
    images: Rc<RefCell<HashMap<TextureRef, Rc<str>>>>,
}

/// Junta os padrões que as formas da vista usam, sem repetir.
pub struct TextureDefs<'a> {
    camera: Camera,
    enabled: bool,
    store: Option<&'a dyn TextureStore>,
    cache: Option<&'a TextureDataCache>,
    patterns: Vec<PatternSvg>,
}

impl<'a> TextureDefs<'a> {
    /// Desenha texturas: `store` lê as enviadas (sem ele, só o pacote).
    #[must_use]
    pub fn new(
        camera: Camera,
        store: Option<&'a dyn TextureStore>,
        cache: &'a TextureDataCache,
    ) -> Self {
        Self {
            camera,
            enabled: true,
            store,
            cache: Some(cache),
            patterns: Vec::new(),
        }
    }

    /// Não desenha texturas: toda pintura sai pela cor de reserva.
    #[must_use]
    pub const fn fallback_only(camera: Camera) -> Self {
        Self {
            camera,
            enabled: false,
            store: None,
            cache: None,
            patterns: Vec::new(),
        }
    }

    /// O atributo SVG da pintura; registra o padrão quando é textura.
    ///
    /// # Errors
    ///
    /// [`CameraError::World`] quando a origem do mundo sai da tela
    /// representável.
    pub fn paint(&mut self, paint: &Paint) -> Result<PaintSvg, CameraError> {
        let Paint::Texture {
            texture,
            scale,
            rotation,
            offset,
            ..
        } = paint
        else {
            return Ok(color_of(paint, false));
        };
        if !self.enabled {
            return Ok(color_of(paint, false));
        }
        let Some(href) = self.image_href(texture) else {
            return Ok(color_of(paint, true));
        };
        let id = pattern_id(texture, scale.get(), *rotation, *offset);
        if !self.patterns.iter().any(|pattern| pattern.id == id) {
            let moved = WorldPoint::new(offset.x(), offset.y())?;
            let anchor = self.camera.world_to_screen(moved)?;
            self.patterns.push(PatternSvg {
                id: id.clone(),
                x: anchor.x(),
                y: anchor.y(),
                size: scale.get() * self.camera.zoom().get(),
                rotation: rotation.degrees(),
                href,
            });
        }
        Ok(PaintSvg {
            value: format!("url(#{id})"),
            missing: false,
        })
    }

    /// Os padrões usados, na ordem em que apareceram.
    #[must_use]
    pub fn into_patterns(self) -> Vec<PatternSvg> {
        self.patterns
    }

    fn image_href(&self, texture: &TextureRef) -> Option<Rc<str>> {
        if let Some(found) = self
            .cache
            .and_then(|cache| cache.images.borrow().get(texture).cloned())
        {
            return Some(found);
        }
        let bytes = self.bytes_of(texture)?;
        let href: Rc<str> = data_uri(&bytes).into();
        if let Some(cache) = self.cache {
            cache
                .images
                .borrow_mut()
                .insert(texture.clone(), Rc::clone(&href));
        }
        Some(href)
    }

    fn bytes_of(&self, texture: &TextureRef) -> Option<Vec<u8>> {
        match texture {
            TextureRef::Builtin { id } => TexturePack::find_id(id).map(|pack| pack.bytes.to_vec()),
            TextureRef::Upload { hash } => self.stored_bytes(hash),
        }
    }

    fn stored_bytes(&self, hash: &ContentHash) -> Option<Vec<u8>> {
        let loaded = self.store?.load(hash);
        loaded.unwrap_or_else(|error| {
            tracing::warn!(%error, "texture cache unreadable; drawing the fallback color");
            None
        })
    }
}

fn color_of(paint: &Paint, missing: bool) -> PaintSvg {
    PaintSvg {
        value: paint.fallback_color().to_hex(),
        missing,
    }
}

/// `tex-<origem>-<escala>-<giro>-<x>-<y>`: só a mesma textura, do mesmo jeito,
/// é um padrão só.
fn pattern_id(
    texture: &TextureRef,
    scale: f32,
    rotation: Rotation,
    offset: TextureOffset,
) -> String {
    let source = match texture {
        TextureRef::Builtin { id } => format!("b-{}", id.as_str()),
        TextureRef::Upload { hash } => format!("u-{}", hash.as_str()),
    };
    let [scale, turn, x, y] = [scale, rotation.degrees(), offset.x(), offset.y()].map(f32::to_bits);
    format!("tex-{source}-{scale:08x}-{turn:08x}-{x:08x}-{y:08x}")
}

pub(super) fn data_uri(bytes: &[u8]) -> String {
    let mime = match bytes {
        [0xFF, 0xD8, ..] => "image/jpeg",
        [b'R', b'I', b'F', b'F', ..] => "image/webp",
        _ => "image/png",
    };
    format!("data:{mime};base64,{}", STANDARD.encode(bytes))
}

#[cfg(test)]
mod tests {
    use daidalos_core::document::{Color, Rotation, TextureId, TextureOffset, TextureScale};
    use daidalos_core::geometry::PixelsPerCell;

    use super::*;
    use crate::services::InMemoryTextureStore;

    fn camera(x: f32, y: f32, zoom: f32) -> Camera {
        Camera::new(
            WorldPoint::new(x, y).unwrap(),
            PixelsPerCell::new(zoom).unwrap(),
        )
    }

    fn builtin(id: &str, scale: f32) -> Paint {
        Paint::Texture {
            texture: TextureRef::Builtin {
                id: TextureId::new(id).unwrap(),
            },
            scale: TextureScale::new(scale).unwrap(),
            fallback: Color::rgb(1, 2, 3),
            rotation: Rotation::default(),
            offset: TextureOffset::default(),
        }
    }

    fn upload(hash: &daidalos_core::document::ContentHash) -> Paint {
        Paint::Texture {
            texture: TextureRef::Upload { hash: hash.clone() },
            scale: TextureScale::DEFAULT,
            fallback: Color::rgb(9, 8, 7),
            rotation: Rotation::default(),
            offset: TextureOffset::default(),
        }
    }

    fn turned(rotation: f32, offset: (f32, f32)) -> Paint {
        Paint::Texture {
            texture: TextureRef::Builtin {
                id: TextureId::new("pedra-lisa").unwrap(),
            },
            scale: TextureScale::new(2.0).unwrap(),
            fallback: Color::rgb(1, 2, 3),
            rotation: Rotation::new(rotation).unwrap(),
            offset: TextureOffset::new(offset.0, offset.1).unwrap(),
        }
    }

    fn only_pattern(camera: Camera, paint: &Paint) -> PatternSvg {
        let cache = TextureDataCache::default();
        let mut defs = TextureDefs::new(camera, None, &cache);
        defs.paint(paint).unwrap();
        defs.into_patterns().remove(0)
    }

    #[test]
    fn no_turn_and_no_offset_keeps_the_anchor_at_the_world_origin() {
        let pattern = only_pattern(camera(-0.5, -1.0, 70.0), &turned(0.0, (0.0, 0.0)));
        assert_eq!((pattern.x, pattern.y, pattern.size), (35.0, 70.0, 140.0));
        assert_eq!(pattern.rotation, 0.0);
    }

    #[test]
    fn offset_of_half_a_cell_moves_the_anchor_by_half_a_cell_of_pixels() {
        let pattern = only_pattern(camera(0.0, 0.0, 70.0), &turned(0.0, (0.5, -1.0)));
        assert_eq!((pattern.x, pattern.y, pattern.size), (35.0, -70.0, 140.0));
    }

    #[test]
    fn pan_and_zoom_keep_the_displaced_anchor_and_turn_on_the_world() {
        let pattern = only_pattern(camera(-1.0, 2.0, 140.0), &turned(45.0, (0.5, 0.0)));
        assert_eq!((pattern.x, pattern.y, pattern.size), (210.0, -280.0, 280.0));
        assert_eq!(pattern.rotation, 45.0);
    }

    #[test]
    fn another_turn_or_offset_is_another_pattern_and_the_same_one_is_reused() {
        let cache = TextureDataCache::default();
        let mut defs = TextureDefs::new(camera(0.0, 0.0, 70.0), None, &cache);
        let mut id_of =
            |turn: f32, offset: (f32, f32)| defs.paint(&turned(turn, offset)).unwrap().value;
        let ids = [
            id_of(0.0, (0.0, 0.0)),
            id_of(45.0, (0.0, 0.0)),
            id_of(0.0, (0.5, 0.0)),
            id_of(0.0, (0.0, 0.5)),
        ];
        assert_eq!(id_of(45.0, (0.0, 0.0)), ids[1]);
        let distinct: std::collections::HashSet<_> = ids.iter().collect();
        assert_eq!(distinct.len(), 4, "{ids:?}");
        assert_eq!(defs.into_patterns().len(), 4);
    }

    #[test]
    fn solid_paint_is_its_hex_and_registers_nothing() {
        let cache = TextureDataCache::default();
        let mut defs = TextureDefs::new(camera(0.0, 0.0, 70.0), None, &cache);
        let painted = defs
            .paint(&Paint::Solid(Color::rgb(0x8a, 0x82, 0x73)))
            .unwrap();
        assert_eq!(painted.value, "#8a8273");
        assert!(!painted.missing);
        assert_eq!(defs.into_patterns(), Vec::new());
    }

    #[test]
    fn tile_is_scale_times_zoom_anchored_at_the_world_origin() {
        let cache = TextureDataCache::default();
        let mut defs = TextureDefs::new(camera(-0.5, -1.0, 70.0), None, &cache);
        let painted = defs.paint(&builtin("pedra-lisa", 2.0)).unwrap();
        assert!(
            painted.value.starts_with("url(#tex-b-pedra-lisa-"),
            "{painted:?}"
        );
        let pattern = &defs.into_patterns()[0];
        assert_eq!((pattern.x, pattern.y, pattern.size), (35.0, 70.0, 140.0));
        assert!(pattern.href.starts_with("data:image/png;base64,"));
    }

    #[test]
    fn panning_moves_the_anchor_by_the_same_pixels() {
        let cache = TextureDataCache::default();
        let anchor = |x: f32| {
            let mut defs = TextureDefs::new(camera(x, 0.0, 70.0), None, &cache);
            defs.paint(&builtin("pedra-lisa", 2.0)).unwrap();
            defs.into_patterns()[0].x
        };
        assert!((anchor(-1.0) - anchor(-1.5) + 35.0).abs() < 1e-4);
    }

    #[test]
    fn doubling_the_zoom_doubles_the_tile() {
        let cache = TextureDataCache::default();
        let tile = |zoom: f32| {
            let mut defs = TextureDefs::new(camera(0.0, 0.0, zoom), None, &cache);
            defs.paint(&builtin("pedra-lisa", 2.0)).unwrap();
            defs.into_patterns()[0].size
        };
        assert_eq!((tile(70.0), tile(140.0)), (140.0, 280.0));
    }

    #[test]
    fn same_texture_and_scale_make_one_pattern_and_another_scale_a_second() {
        let cache = TextureDataCache::default();
        let mut defs = TextureDefs::new(camera(0.0, 0.0, 70.0), None, &cache);
        let first = defs.paint(&builtin("pedra-lisa", 2.0)).unwrap();
        let again = defs.paint(&builtin("pedra-lisa", 2.0)).unwrap();
        defs.paint(&builtin("pedra-lisa", 4.0)).unwrap();
        assert_eq!(first, again);
        assert_eq!(defs.into_patterns().len(), 2);
    }

    #[test]
    fn upload_in_the_store_is_embedded_and_absent_one_falls_back() {
        let store = InMemoryTextureStore::default();
        let image = store.import(TexturePack::all()[1].bytes).unwrap();
        let absent = daidalos_core::document::ContentHash::from_hex(&"ab".repeat(32)).unwrap();
        let cache = TextureDataCache::default();
        let mut defs = TextureDefs::new(camera(0.0, 0.0, 70.0), Some(&store), &cache);
        let present = defs.paint(&upload(&image.hash)).unwrap();
        let missing = defs.paint(&upload(&absent)).unwrap();
        assert!(present.value.starts_with("url(#tex-u-"), "{present:?}");
        assert_eq!(
            missing,
            PaintSvg {
                value: "#090807".to_owned(),
                missing: true
            }
        );
        assert_eq!(defs.into_patterns().len(), 1);
    }

    #[test]
    fn upload_without_any_store_is_missing() {
        let hash = daidalos_core::document::ContentHash::from_hex(&"cd".repeat(32)).unwrap();
        let cache = TextureDataCache::default();
        let mut defs = TextureDefs::new(camera(0.0, 0.0, 70.0), None, &cache);
        assert!(defs.paint(&upload(&hash)).unwrap().missing);
    }

    #[test]
    fn fallback_only_never_draws_textures() {
        let mut defs = TextureDefs::fallback_only(camera(0.0, 0.0, 70.0));
        let painted = defs.paint(&builtin("pedra-lisa", 2.0)).unwrap();
        assert_eq!(painted.value, "#010203");
        assert!(!painted.missing);
    }
}
