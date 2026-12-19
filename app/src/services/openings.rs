//! Os sprites de porta e janela, embutidos no binário. Os PNGs saem de
//! `cargo xtask opening-art`.

use daidalos_core::document::OpeningSprite;

macro_rules! sprite_png {
    ($name:literal) => {
        include_bytes!(concat!("../../assets/openings/", $name, ".png"))
    };
}

const SPRITES: [OpeningSprite; 7] = [
    OpeningSprite::DoorWood,
    OpeningSprite::DoorReinforced,
    OpeningSprite::DoorDouble,
    OpeningSprite::DoorGrate,
    OpeningSprite::WindowGlass,
    OpeningSprite::WindowBars,
    OpeningSprite::WindowShutter,
];

/// O pacote dos sprites de abertura.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::OpeningPack;
/// use daidalos_core::document::OpeningSprite;
///
/// assert_eq!(OpeningPack::all().len(), 7);
/// assert!(OpeningPack::bytes(OpeningSprite::DoorWood).starts_with(b"\x89PNG"));
/// ```
#[derive(Debug, Clone, Copy)]
pub struct OpeningPack;

impl OpeningPack {
    /// Os sprites na ordem de exibição: as portas e depois as janelas.
    #[must_use]
    pub fn all() -> &'static [OpeningSprite] {
        &SPRITES
    }

    /// O PNG de 280 x 160 do sprite.
    #[must_use]
    pub const fn bytes(sprite: OpeningSprite) -> &'static [u8] {
        match sprite {
            OpeningSprite::DoorWood => sprite_png!("porta-madeira"),
            OpeningSprite::DoorReinforced => sprite_png!("porta-reforcada"),
            OpeningSprite::DoorDouble => sprite_png!("porta-dupla"),
            OpeningSprite::DoorGrate => sprite_png!("porta-grade"),
            OpeningSprite::WindowGlass => sprite_png!("janela-vidro"),
            OpeningSprite::WindowBars => sprite_png!("janela-grades"),
            OpeningSprite::WindowShutter => sprite_png!("janela-venezianas"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use daidalos_core::document::OpeningKind;

    /// Largura e altura gravadas no `IHDR`, que abre todo PNG.
    fn png_size(bytes: &[u8]) -> (u32, u32) {
        let field = |start: usize| {
            u32::from_be_bytes(bytes[start..start + 4].try_into().expect("four bytes"))
        };
        (field(16), field(20))
    }

    #[test]
    fn every_sprite_has_an_embedded_png_of_280_by_160() {
        for &sprite in OpeningPack::all() {
            let bytes = OpeningPack::bytes(sprite);
            assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "{sprite:?}");
            assert_eq!(png_size(bytes), (280, 160), "{sprite:?}");
        }
    }

    #[test]
    fn no_two_sprites_share_the_same_art() {
        let sprites = OpeningPack::all();
        for (index, &first) in sprites.iter().enumerate() {
            for &second in &sprites[index + 1..] {
                let differ = OpeningPack::bytes(first) != OpeningPack::bytes(second);
                assert!(differ, "{first:?} and {second:?}");
            }
        }
    }

    #[test]
    fn pack_lists_the_four_doors_before_the_three_windows() {
        let kinds: Vec<OpeningKind> = OpeningPack::all().iter().map(|one| one.kind()).collect();
        let (doors, windows) = kinds.split_at(4);
        assert_eq!(doors, [OpeningKind::Door; 4]);
        assert_eq!(windows, [OpeningKind::Window; 3]);
    }
}
