//! Catálogo do pacote inicial de texturas, embutido no binário.

use daidalos_core::document::{Color, TextureId};

/// Uma textura do pacote inicial.
#[derive(Debug, Clone, Copy)]
pub struct PackTexture {
    /// Id gravado no documento (`pedra-lisa`).
    pub id: &'static str,
    /// Chave Fluent do nome (`texture-pedra-lisa`).
    pub name_key: &'static str,
    /// PNG embutido.
    pub bytes: &'static [u8],
    /// Cor média do PNG, usada como cor de reserva.
    pub fallback: Color,
}

macro_rules! pack_texture {
    ($id:literal, $red:expr, $green:expr, $blue:expr) => {
        PackTexture {
            id: $id,
            name_key: concat!("texture-", $id),
            bytes: include_bytes!(concat!("../../../assets/textures/", $id, ".png")),
            fallback: Color::rgb($red, $green, $blue),
        }
    };
}

const PACK: [PackTexture; 10] = [
    pack_texture!("pedra-lisa", 137, 129, 114),
    pack_texture!("pedra-musgosa", 96, 114, 78),
    pack_texture!("laje-escura", 65, 64, 61),
    pack_texture!("tabua-de-carvalho", 129, 99, 65),
    pack_texture!("terra-batida", 121, 105, 78),
    pack_texture!("grama-curta", 111, 126, 74),
    pack_texture!("areia-fina", 202, 181, 139),
    pack_texture!("agua-rasa", 84, 116, 127),
    pack_texture!("tijolo-velho", 147, 80, 61),
    pack_texture!("cascalho", 107, 100, 89),
];

/// O pacote inicial.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::TexturePack;
///
/// assert_eq!(TexturePack::all().len(), 10);
/// assert!(TexturePack::find("pedra-lisa").is_some());
/// assert!(TexturePack::find("inexistente").is_none());
/// ```
#[derive(Debug, Clone, Copy)]
pub struct TexturePack;

impl TexturePack {
    /// As texturas na ordem de exibição.
    #[must_use]
    pub fn all() -> &'static [PackTexture] {
        &PACK
    }

    /// A textura do pacote com esse id, ou `None` quando não é do pacote.
    #[must_use]
    pub fn find(id: &str) -> Option<&'static PackTexture> {
        PACK.iter().find(|texture| texture.id == id)
    }

    /// Como [`TexturePack::find`], a partir do id do documento.
    #[must_use]
    pub fn find_id(id: &TextureId) -> Option<&'static PackTexture> {
        Self::find(id.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Translator;
    use daidalos_core::texture::check_texture_image;

    const EXPECTED_IDS: [&str; 10] = [
        "pedra-lisa",
        "pedra-musgosa",
        "laje-escura",
        "tabua-de-carvalho",
        "terra-batida",
        "grama-curta",
        "areia-fina",
        "agua-rasa",
        "tijolo-velho",
        "cascalho",
    ];

    #[test]
    fn pack_has_the_ten_ids_of_phase_one() {
        let ids: Vec<&str> = TexturePack::all()
            .iter()
            .map(|texture| texture.id)
            .collect();
        assert_eq!(ids, EXPECTED_IDS);
    }

    #[test]
    fn every_id_is_a_valid_texture_id() {
        for texture in TexturePack::all() {
            assert!(TextureId::new(texture.id).is_ok(), "{}", texture.id);
        }
    }

    #[test]
    fn every_texture_has_a_translated_name() {
        let translator = Translator::pt_br().expect("ftl files parse");
        for texture in TexturePack::all() {
            assert_ne!(translator.tr(texture.name_key), texture.name_key);
        }
    }

    #[test]
    fn every_embedded_png_passes_the_core_check() {
        for texture in TexturePack::all() {
            let checked = check_texture_image(texture.bytes);
            assert!(checked.is_ok(), "{}: {checked:?}", texture.id);
        }
    }

    #[test]
    fn fallback_matches_the_decoded_average_within_two_per_channel() {
        for texture in TexturePack::all() {
            let average = check_texture_image(texture.bytes).expect("valid").average;
            let near = |left: u8, right: u8| left.abs_diff(right) <= 2;
            let ok = near(average.red(), texture.fallback.red())
                && near(average.green(), texture.fallback.green())
                && near(average.blue(), texture.fallback.blue());
            assert!(
                ok,
                "{}: average {average:?}, fallback {:?}",
                texture.id, texture.fallback
            );
        }
    }

    #[test]
    fn id_outside_the_pack_is_none() {
        assert!(TexturePack::find("nao-existe").is_none());
        let id = TextureId::new("nao-existe").expect("valid id shape");
        assert!(TexturePack::find_id(&id).is_none());
    }
}
