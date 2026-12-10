//! Catálogo do set inicial de objetos, embutido no binário.

use daidalos_core::document::{Color, LightRadius, LightSource, ObjectAssetId, ObjectSize};

/// Tema de um objeto do set, na ordem em que o painel os mostra.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::ObjectTheme;
///
/// assert_eq!(ObjectTheme::ALL[0], ObjectTheme::Dungeon);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ObjectTheme {
    /// Masmorra.
    Dungeon,
    /// Taverna.
    Tavern,
    /// Natureza.
    Nature,
    /// Acampamento.
    Camp,
    /// Cidade.
    City,
}

impl ObjectTheme {
    /// Todos os temas, na ordem de exibição.
    pub const ALL: [Self; 5] = [
        Self::Dungeon,
        Self::Tavern,
        Self::Nature,
        Self::Camp,
        Self::City,
    ];
}

/// Um objeto do set inicial.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::ObjectPack;
///
/// let table = ObjectPack::find("mesa-larga").ok_or("in the pack")?;
/// assert_eq!(table.name_key, "object-mesa-larga");
/// # Ok::<(), &str>(())
/// ```
#[derive(Debug, Clone, Copy)]
pub struct PackObject {
    /// Id gravado no documento (`barril`).
    pub id: &'static str,
    /// Tema do painel.
    pub theme: ObjectTheme,
    /// Chave Fluent do nome (`object-barril`).
    pub name_key: &'static str,
    /// Largura em células, na escala 1.
    pub width: u8,
    /// Altura em células, na escala 1.
    pub height: u8,
    /// PNG embutido.
    pub bytes: &'static [u8],
}

impl PackObject {
    /// O tamanho como o documento o grava.
    ///
    /// # Panics
    ///
    /// Não ocorre: os tamanhos do catálogo ficam dentro da faixa do core.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::ObjectPack;
    ///
    /// let barrel = ObjectPack::find("barril").ok_or("in the pack")?;
    /// assert_eq!(barrel.size().width(), 1.0);
    /// # Ok::<(), &str>(())
    /// ```
    #[must_use]
    #[expect(
        clippy::expect_used,
        reason = "os tamanhos são literais do catálogo, conferidos pelos testes"
    )]
    pub fn size(&self) -> ObjectSize {
        ObjectSize::new(f32::from(self.width), f32::from(self.height))
            .expect("pack sizes are 1..=4 cells, inside 0.1..=40")
    }

    /// A luz com que o objeto nasce no mapa, se é um dos que ardem.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::ObjectPack;
    ///
    /// let torch = ObjectPack::find("tocha").ok_or("in the pack")?;
    /// assert!(torch.light().is_some());
    /// # Ok::<(), &str>(())
    /// ```
    #[must_use]
    pub fn light(&self) -> Option<LightSource> {
        let (color, radius) = match self.id {
            "tocha" => (Color::rgb(0xff, 0xb4, 0x5c), 6.0),
            "vela" => (Color::rgb(0xff, 0xcf, 0x8a), 2.0),
            "lanterna" => (Color::rgb(0xff, 0xd9, 0xa0), 5.0),
            "braseiro" | "lareira" => (Color::rgb(0xff, 0x9a, 0x4a), 5.0),
            "fogueira" => (Color::rgb(0xff, 0x8c, 0x3a), 7.0),
            "poste" => (Color::rgb(0xff, 0xe2, 0xb0), 6.0),
            _ => return None,
        };
        Some(glow(color, radius))
    }

    /// Se o objeto nasce fazendo sombra.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::ObjectPack;
    ///
    /// let pillar = ObjectPack::find("pilar").ok_or("in the pack")?;
    /// assert!(pillar.blocks_light());
    /// # Ok::<(), &str>(())
    /// ```
    #[must_use]
    pub fn blocks_light(&self) -> bool {
        matches!(
            self.id,
            "pilar"
                | "estante"
                | "pedregulho"
                | "caixas-empilhadas"
                | "estatua"
                | "arvore"
                | "pinheiro"
        )
    }
}

/// A luz de um objeto do set: intensidade 0,9 e suavidade 0,5, as da
/// ferramenta Luz.
#[expect(
    clippy::expect_used,
    reason = "os raios são literais do catálogo, conferidos pelos testes"
)]
fn glow(color: Color, radius: f32) -> LightSource {
    LightSource {
        color,
        radius: LightRadius::new(radius).expect("pack radii are 2..=7, inside 0.5..=40"),
        ..LightSource::DEFAULT
    }
}

macro_rules! pack_object {
    ($id:literal, $theme:ident, $width:literal, $height:literal) => {
        PackObject {
            id: $id,
            theme: ObjectTheme::$theme,
            name_key: concat!("object-", $id),
            width: $width,
            height: $height,
            bytes: include_bytes!(concat!("../../../assets/objects/", $id, ".png")),
        }
    };
}

#[rustfmt::skip]
const PACK: [PackObject; 63] = [
    pack_object!("barril", Dungeon, 1, 1),
    pack_object!("bau", Dungeon, 1, 1),
    pack_object!("caixote", Dungeon, 1, 1),
    pack_object!("mesa-de-pedra", Dungeon, 2, 1),
    pack_object!("sarcofago", Dungeon, 1, 2),
    pack_object!("altar", Dungeon, 2, 1),
    pack_object!("estatua", Dungeon, 1, 1),
    pack_object!("pilar", Dungeon, 1, 1),
    pack_object!("braseiro", Dungeon, 1, 1),
    pack_object!("ossos", Dungeon, 1, 1),
    pack_object!("caveira", Dungeon, 1, 1),
    pack_object!("entulho", Dungeon, 1, 1),
    pack_object!("tocha", Dungeon, 1, 1),
    pack_object!("mesa-redonda", Tavern, 1, 1),
    pack_object!("mesa-comprida", Tavern, 3, 1),
    pack_object!("cadeira", Tavern, 1, 1),
    pack_object!("banco", Tavern, 2, 1),
    pack_object!("cama", Tavern, 1, 2),
    pack_object!("estante", Tavern, 2, 1),
    pack_object!("balcao", Tavern, 3, 1),
    pack_object!("lareira", Tavern, 2, 1),
    pack_object!("tapete", Tavern, 3, 2),
    pack_object!("caneca", Tavern, 1, 1),
    pack_object!("vela", Tavern, 1, 1),
    pack_object!("tonel-deitado", Tavern, 2, 1),
    pack_object!("prato-de-comida", Tavern, 1, 1),
    pack_object!("mesa-larga", Tavern, 3, 2),
    pack_object!("arvore", Nature, 2, 2),
    pack_object!("pinheiro", Nature, 2, 2),
    pack_object!("arbusto", Nature, 1, 1),
    pack_object!("pedregulho", Nature, 1, 1),
    pack_object!("pedra-pequena", Nature, 1, 1),
    pack_object!("tronco-caido", Nature, 3, 1),
    pack_object!("toco", Nature, 1, 1),
    pack_object!("cogumelos", Nature, 1, 1),
    pack_object!("flores", Nature, 1, 1),
    pack_object!("moita", Nature, 1, 1),
    pack_object!("vitoria-regia", Nature, 1, 1),
    pack_object!("galhos", Nature, 1, 1),
    pack_object!("fogueira", Camp, 1, 1),
    pack_object!("barraca", Camp, 2, 2),
    pack_object!("saco-de-dormir", Camp, 1, 2),
    pack_object!("mochila", Camp, 1, 1),
    pack_object!("lenha", Camp, 1, 1),
    pack_object!("caldeirao", Camp, 1, 1),
    pack_object!("carroca", Camp, 2, 3),
    pack_object!("suporte-de-armas", Camp, 2, 1),
    pack_object!("lanterna", Camp, 1, 1),
    pack_object!("saco", Camp, 1, 1),
    pack_object!("corda", Camp, 1, 1),
    pack_object!("alvo-de-treino", Camp, 1, 1),
    pack_object!("poco", City, 2, 2),
    pack_object!("barraca-de-feira", City, 3, 2),
    pack_object!("banca-de-peixe", City, 2, 1),
    pack_object!("fonte", City, 3, 3),
    pack_object!("poste", City, 1, 1),
    pack_object!("placa", City, 1, 1),
    pack_object!("barco-a-remo", City, 2, 4),
    pack_object!("ancora", City, 1, 1),
    pack_object!("rede", City, 1, 1),
    pack_object!("caixas-empilhadas", City, 1, 1),
    pack_object!("bebedouro", City, 2, 1),
    pack_object!("canteiro", City, 2, 1),
];

/// O set inicial.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::ObjectPack;
///
/// assert_eq!(ObjectPack::all().len(), 63);
/// assert!(ObjectPack::find("inexistente").is_none());
/// ```
#[derive(Debug, Clone, Copy)]
pub struct ObjectPack;

impl ObjectPack {
    /// Os objetos na ordem de exibição, agrupados por tema.
    #[must_use]
    pub fn all() -> &'static [PackObject] {
        &PACK
    }

    /// O objeto do set com esse id, ou `None` quando não é do set.
    #[must_use]
    pub fn find(id: &str) -> Option<&'static PackObject> {
        PACK.iter().find(|object| object.id == id)
    }

    /// Como [`ObjectPack::find`], a partir do id do documento.
    #[must_use]
    pub fn find_id(id: &ObjectAssetId) -> Option<&'static PackObject> {
        Self::find(id.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_side(bytes: &[u8], offset: usize) -> u32 {
        let field = bytes[offset..offset + 4].try_into().expect("4 bytes");
        u32::from_be_bytes(field)
    }

    #[test]
    fn catalog_has_63_unique_valid_ids() {
        let mut ids = std::collections::HashSet::new();
        for object in ObjectPack::all() {
            assert!(ObjectAssetId::new(object.id).is_ok(), "{}", object.id);
            assert!(ids.insert(object.id), "repeated {}", object.id);
        }
        assert_eq!(ids.len(), 63);
    }

    #[test]
    fn each_theme_has_its_count() {
        let count = |theme| {
            let of_theme = ObjectPack::all()
                .iter()
                .filter(|object| object.theme == theme);
            of_theme.count()
        };
        assert_eq!(ObjectTheme::ALL.map(count), [13, 14, 12, 12, 12]);
    }

    #[test]
    fn declared_size_matches_the_png_at_200_pixels_per_cell() {
        for object in ObjectPack::all() {
            let pixels = (png_side(object.bytes, 16), png_side(object.bytes, 20));
            let declared = (
                u32::from(object.width) * 200,
                u32::from(object.height) * 200,
            );
            assert_eq!(pixels, declared, "{}", object.id);
            assert_eq!(object.size().height(), f32::from(object.height));
        }
    }

    #[test]
    fn find_returns_the_object_or_none() {
        let id = ObjectAssetId::new("carroca").expect("valid id");
        let cart = ObjectPack::find_id(&id).expect("in the pack");
        assert_eq!(
            (cart.width, cart.height, cart.theme),
            (2, 3, ObjectTheme::Camp)
        );
        assert!(ObjectPack::find("nao-existe").is_none());
    }

    #[test]
    fn the_seven_lit_objects_carry_the_contract_light() {
        let lit: Vec<_> = ObjectPack::all()
            .iter()
            .filter_map(|object| object.light().map(|light| (object.id, light)))
            .map(|(id, light)| {
                assert_eq!(light.intensity.get(), 0.9, "{id}");
                assert_eq!(light.softness.get(), 0.5, "{id}");
                (id, light.color.to_hex(), light.radius.get())
            })
            .collect();
        let expected = [
            ("braseiro", "#ff9a4a", 5.0),
            ("tocha", "#ffb45c", 6.0),
            ("lareira", "#ff9a4a", 5.0),
            ("vela", "#ffcf8a", 2.0),
            ("fogueira", "#ff8c3a", 7.0),
            ("lanterna", "#ffd9a0", 5.0),
            ("poste", "#ffe2b0", 6.0),
        ];
        assert_eq!(
            lit,
            expected.map(|(id, hex, radius)| (id, hex.to_owned(), radius))
        );
    }

    #[test]
    fn only_the_seven_solid_objects_block_light() {
        let blockers: Vec<_> = ObjectPack::all()
            .iter()
            .filter(|object| object.blocks_light())
            .map(|object| object.id)
            .collect();
        let expected = [
            "estatua",
            "pilar",
            "estante",
            "arvore",
            "pinheiro",
            "pedregulho",
            "caixas-empilhadas",
        ];
        assert_eq!(blockers, expected);
    }
}
