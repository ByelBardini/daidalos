//! Leitura e validação do `kit.json`, o arquivo opcional na raiz da pasta de um kit.

use std::collections::{BTreeMap, BTreeSet};

use daidalos_core::document::{
    Color, ColorError, LightRadius, LightSource, LightingError, ObjectError, ObjectSize,
};
use daidalos_core::library::{MAX_TAGS_PER_MAP, TagName, TagNameError};
use serde::Deserialize;
use thiserror::Error;

pub(super) const MAX_NAME_CHARS: usize = 80;

/// Por que um `kit.json` foi ignorado, citando o campo e o valor recusado.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{KitManifest, ManifestProblem};
///
/// let refused = KitManifest::parse(r#"{"px_por_celula": 9}"#);
/// assert_eq!(refused, Err(ManifestProblem::PixelsPerCell { value: 9 }));
/// ```
#[derive(Debug, Clone, PartialEq, Error)]
pub enum ManifestProblem {
    /// JSON quebrado, campo desconhecido ou valor de outro tipo.
    #[error("kit.json must follow the kit format, failed at line {line}: {detail}")]
    Json {
        /// Linha do erro, a partir de 1.
        line: usize,
        /// Motivo dado pelo leitor.
        detail: String,
    },
    /// Nome em branco, com caractere de controle ou longo demais.
    #[error("kit.json {at} must have 1..={MAX_NAME_CHARS} visible characters, got {value:?}")]
    Name {
        /// O campo do nome.
        at: String,
        /// O nome recusado, como chegou.
        value: String,
    },
    /// `px_por_celula` fora da faixa.
    #[error("kit.json px_por_celula must be 10..=1000, got {value}")]
    PixelsPerCell {
        /// O valor recusado.
        value: i64,
    },
    /// `celulas` fora da faixa do [`ObjectSize`].
    #[error("kit.json {at}: {source}")]
    Cells {
        /// O campo.
        at: String,
        /// A recusa do core.
        source: ObjectError,
    },
    /// `cor` que não é `#rrggbb`.
    #[error("kit.json {at}: {source}")]
    Color {
        /// O campo.
        at: String,
        /// A recusa do core.
        source: ColorError,
    },
    /// `raio` fora da faixa da luz do core.
    #[error("kit.json {at}: {source}")]
    Radius {
        /// O campo.
        at: String,
        /// A recusa do core.
        source: LightingError,
    },
    /// Tag vazia ou longa demais.
    #[error("kit.json {at}: {source}, in {value:?}")]
    Tag {
        /// O campo.
        at: String,
        /// A tag recusada, como chegou.
        value: String,
        /// A recusa do core.
        source: TagNameError,
    },
    /// Mais tags num objeto do que um asset aceita.
    #[error("kit.json {at} must have at most {MAX_TAGS_PER_MAP} tags, got {count}")]
    TooManyTags {
        /// O campo.
        at: String,
        /// Quantas sobraram depois de unir as repetidas.
        count: usize,
    },
}

/// Resolução das imagens de um kit: pixels originais por célula, em `10..=1000`.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::KitPixelsPerCell;
///
/// assert_eq!(KitPixelsPerCell::default().get(), 200);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KitPixelsPerCell(u16);

impl KitPixelsPerCell {
    /// O número guardado.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::KitManifest;
    ///
    /// let manifest = KitManifest::parse(r#"{"px_por_celula": 256}"#)?;
    /// assert_eq!(manifest.pixels_per_cell.get(), 256);
    /// # Ok::<(), daidalos_app::services::ManifestProblem>(())
    /// ```
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }
}

impl Default for KitPixelsPerCell {
    /// 200, a resolução do set embutido.
    fn default() -> Self {
        Self(200)
    }
}

impl TryFrom<i64> for KitPixelsPerCell {
    type Error = ManifestProblem;

    fn try_from(value: i64) -> Result<Self, Self::Error> {
        match u16::try_from(value) {
            Ok(pixels @ 10..=1000) => Ok(Self(pixels)),
            _ => Err(ManifestProblem::PixelsPerCell { value }),
        }
    }
}

/// O que o `kit.json` diz de um objeto, já validado.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::KitManifest;
///
/// let manifest = KitManifest::parse(r#"{"objetos": {"pilar.png": {"bloqueia_luz": true}}}"#)?;
/// assert!(manifest.objects["pilar.png"].blocks_light);
/// # Ok::<(), daidalos_app::services::ManifestProblem>(())
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
pub struct KitObjectRules {
    /// Nome dado pelo kit, sem espaços nas pontas.
    pub name: Option<String>,
    /// Tamanho fixo em células; sem ele o tamanho sai dos pixels.
    pub cells: Option<ObjectSize>,
    /// A luz com que o objeto nasce.
    pub light: Option<LightSource>,
    /// Se o objeto nasce fazendo sombra.
    pub blocks_light: bool,
    /// Tags de fábrica, sem repetidas (sem caixa), na ordem do arquivo.
    pub tags: Vec<TagName>,
}

/// Um `kit.json` lido e validado por inteiro. As chaves dos mapas são os
/// caminhos relativos à pasta do kit, com `/`.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::KitManifest;
///
/// let manifest = KitManifest::parse(r#"{"nome": "Masmorra gelada"}"#)?;
/// assert_eq!(manifest.name.as_deref(), Some("Masmorra gelada"));
/// # Ok::<(), daidalos_app::services::ManifestProblem>(())
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
pub struct KitManifest {
    /// Nome do kit; sem ele vale o nome da pasta.
    pub name: Option<String>,
    /// Resolução das imagens.
    pub pixels_per_cell: KitPixelsPerCell,
    /// Regras por objeto.
    pub objects: BTreeMap<String, KitObjectRules>,
    /// Nome por textura (`None`: a entrada existe e não troca o nome).
    pub textures: BTreeMap<String, Option<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawManifest {
    nome: Option<String>,
    px_por_celula: Option<i64>,
    #[serde(default)]
    objetos: BTreeMap<String, RawObjectRules>,
    #[serde(default)]
    texturas: BTreeMap<String, RawTextureRules>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawObjectRules {
    nome: Option<String>,
    celulas: Option<[f32; 2]>,
    luz: Option<RawLight>,
    #[serde(default)]
    bloqueia_luz: bool,
    #[serde(default)]
    tags: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTextureRules {
    nome: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLight {
    cor: Option<String>,
    raio: Option<f32>,
}

impl KitManifest {
    /// Lê o texto de um `kit.json`; aceita o BOM que o Bloco de Notas grava.
    ///
    /// # Errors
    ///
    /// [`ManifestProblem`] no primeiro campo recusado: o arquivo vale inteiro
    /// ou não vale.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::KitManifest;
    ///
    /// assert!(KitManifest::parse("{}").is_ok());
    /// assert!(KitManifest::parse(r#"{"autor": "eu"}"#).is_err());
    /// ```
    pub fn parse(text: &str) -> Result<Self, ManifestProblem> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let raw: RawManifest = serde_json::from_str(text).map_err(|error| json_problem(&error))?;
        Self::try_from(raw)
    }
}

impl TryFrom<RawManifest> for KitManifest {
    type Error = ManifestProblem;

    fn try_from(raw: RawManifest) -> Result<Self, Self::Error> {
        let pixels = raw.px_por_celula.map(KitPixelsPerCell::try_from);
        let objects = raw.objetos.into_iter().map(|(path, rules)| {
            let rules = checked_object(&format!("objetos.{path}"), rules)?;
            Ok((path, rules))
        });
        let textures = raw.texturas.into_iter().map(|(path, rules)| {
            let name = checked_name(&format!("texturas.{path}.nome"), rules.nome)?;
            Ok((path, name))
        });
        Ok(Self {
            name: checked_name("nome", raw.nome)?,
            pixels_per_cell: pixels.transpose()?.unwrap_or_default(),
            objects: objects.collect::<Result<_, ManifestProblem>>()?,
            textures: textures.collect::<Result<_, ManifestProblem>>()?,
        })
    }
}

fn json_problem(error: &serde_json::Error) -> ManifestProblem {
    ManifestProblem::Json {
        line: error.line(),
        detail: error.to_string(),
    }
}

fn checked_name(at: &str, name: Option<String>) -> Result<Option<String>, ManifestProblem> {
    let Some(value) = name else {
        return Ok(None);
    };
    let trimmed = value.trim();
    let visible = (1..=MAX_NAME_CHARS).contains(&trimmed.chars().count());
    if !visible || trimmed.chars().any(char::is_control) {
        let at = at.to_owned();
        return Err(ManifestProblem::Name { at, value });
    }
    Ok(Some(trimmed.to_owned()))
}

fn checked_object(at: &str, raw: RawObjectRules) -> Result<KitObjectRules, ManifestProblem> {
    let cells = raw.celulas.map(|[width, height]| {
        ObjectSize::new(width, height).map_err(|source| ManifestProblem::Cells {
            at: format!("{at}.celulas"),
            source,
        })
    });
    let light = raw.luz.map(|light| checked_light(at, light));
    Ok(KitObjectRules {
        name: checked_name(&format!("{at}.nome"), raw.nome)?,
        cells: cells.transpose()?,
        light: light.transpose()?,
        blocks_light: raw.bloqueia_luz,
        tags: checked_tags(&format!("{at}.tags"), raw.tags)?,
    })
}

/// Repetidas (sem caixa) viram a primeira grafia, e só então o limite é contado.
fn checked_tags(at: &str, raw: Vec<String>) -> Result<Vec<TagName>, ManifestProblem> {
    let mut seen = BTreeSet::new();
    let mut tags = Vec::new();
    for value in raw {
        let tag = TagName::new(&value).map_err(|source| {
            let at = at.to_owned();
            ManifestProblem::Tag { at, value, source }
        })?;
        if seen.insert(tag.folded()) {
            tags.push(tag);
        }
    }
    if tags.len() > MAX_TAGS_PER_MAP {
        let (at, count) = (at.to_owned(), tags.len());
        return Err(ManifestProblem::TooManyTags { at, count });
    }
    Ok(tags)
}

fn checked_light(at: &str, raw: RawLight) -> Result<LightSource, ManifestProblem> {
    let mut light = LightSource::DEFAULT;
    if let Some(text) = raw.cor {
        light.color = Color::from_hex(&text).map_err(|source| ManifestProblem::Color {
            at: format!("{at}.luz.cor"),
            source,
        })?;
    }
    if let Some(value) = raw.raio {
        light.radius = LightRadius::new(value).map_err(|source| ManifestProblem::Radius {
            at: format!("{at}.luz.raio"),
            source,
        })?;
    }
    Ok(light)
}

#[cfg(test)]
mod tests;
