use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use crate::document::{DocumentName as MapName, DocumentNameError as MapNameError};

/// Quantas tags um mapa pode ter.
///
/// # Examples
///
/// ```
/// use daidalos_core::library::MAX_TAGS_PER_MAP;
///
/// assert_eq!(MAX_TAGS_PER_MAP, 20);
/// ```
pub const MAX_TAGS_PER_MAP: usize = 20;

/// Quantos níveis de pasta cabem abaixo da raiz (a filha da raiz é o nível 1).
///
/// # Examples
///
/// ```
/// use daidalos_core::library::MAX_FOLDER_DEPTH;
///
/// assert_eq!(MAX_FOLDER_DEPTH, 16);
/// ```
pub const MAX_FOLDER_DEPTH: u8 = 16;

const COPY_SUFFIX: &str = " (cópia)";

/// Tira o espaço das pontas e devolve o texto quando sobram `1..=max` `char`;
/// senão, o tamanho que sobrou.
fn trimmed_within(text: &str, max: usize) -> Result<String, usize> {
    let trimmed = text.trim();
    let length = trimmed.chars().count();
    if !(1..=max).contains(&length) {
        return Err(length);
    }
    Ok(trimmed.to_owned())
}

/// Nome de pasta: sem espaço nas pontas, com 1..=80 caracteres.
///
/// # Examples
///
/// ```
/// use daidalos_core::library::FolderName;
///
/// let name = FolderName::new("  Campanha de Ravenloft ")?;
/// assert_eq!(name.as_str(), "Campanha de Ravenloft");
/// assert!(FolderName::new(" ").is_err());
/// # Ok::<(), daidalos_core::library::FolderNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct FolderName(String);

/// Nome de pasta fora da faixa, citando o tamanho depois do trim.
///
/// # Examples
///
/// ```
/// use daidalos_core::library::{FolderName, FolderNameError};
///
/// assert_eq!(FolderName::new(""), Err(FolderNameError::Length { length: 0 }));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FolderNameError {
    /// Fora de 1..=80 caracteres depois de tirar o espaço das pontas.
    #[error("folder name must have 1..={max} characters after trimming, got {length}", max = FolderName::MAX_CHARS)]
    Length {
        /// Quantos caracteres (`char`) sobraram depois do trim.
        length: usize,
    },
}

impl FolderName {
    /// Tamanho máximo, em `char`, depois do trim.
    pub const MAX_CHARS: usize = 80;

    /// Tira o espaço das pontas e aceita 1..=80 caracteres.
    ///
    /// # Errors
    ///
    /// [`FolderNameError::Length`] quando sobra nada ou mais de 80 `char`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::library::FolderName;
    ///
    /// assert!(FolderName::new(&"é".repeat(80)).is_ok());
    /// assert!(FolderName::new(&"a".repeat(81)).is_err());
    /// ```
    pub fn new(text: &str) -> Result<Self, FolderNameError> {
        trimmed_within(text, Self::MAX_CHARS)
            .map(Self)
            .map_err(|length| FolderNameError::Length { length })
    }

    /// O nome, já sem espaço nas pontas.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::library::FolderName;
    ///
    /// assert_eq!(FolderName::new("Estradas")?.as_str(), "Estradas");
    /// # Ok::<(), daidalos_core::library::FolderNameError>(())
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for FolderName {
    type Error = FolderNameError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text)
    }
}

impl From<FolderName> for String {
    fn from(name: FolderName) -> Self {
        name.0
    }
}

/// Nome de tag: sem espaço nas pontas, com 1..=40 caracteres. Duas tags com o
/// mesmo [`TagName::folded`] são a mesma tag.
///
/// # Examples
///
/// ```
/// use daidalos_core::library::TagName;
///
/// let tag = TagName::new(" Sessão 14 ")?;
/// assert_eq!(tag.as_str(), "Sessão 14");
/// assert_eq!(tag.folded(), TagName::new("SESSÃO 14")?.folded());
/// # Ok::<(), daidalos_core::library::TagNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct TagName(String);

/// Nome de tag fora da faixa, citando o tamanho depois do trim.
///
/// # Examples
///
/// ```
/// use daidalos_core::library::{TagName, TagNameError};
///
/// assert_eq!(TagName::new("  "), Err(TagNameError::Length { length: 0 }));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum TagNameError {
    /// Fora de 1..=40 caracteres depois de tirar o espaço das pontas.
    #[error("tag name must have 1..={max} characters after trimming, got {length}", max = TagName::MAX_CHARS)]
    Length {
        /// Quantos caracteres (`char`) sobraram depois do trim.
        length: usize,
    },
}

impl TagName {
    /// Tamanho máximo, em `char`, depois do trim.
    pub const MAX_CHARS: usize = 40;

    /// Tira o espaço das pontas e aceita 1..=40 caracteres.
    ///
    /// # Errors
    ///
    /// [`TagNameError::Length`] quando sobra nada ou mais de 40 `char`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::library::TagName;
    ///
    /// assert!(TagName::new(&"ç".repeat(40)).is_ok());
    /// assert!(TagName::new(&"a".repeat(41)).is_err());
    /// ```
    pub fn new(text: &str) -> Result<Self, TagNameError> {
        trimmed_within(text, Self::MAX_CHARS)
            .map(Self)
            .map_err(|length| TagNameError::Length { length })
    }

    /// O nome, já sem espaço nas pontas, com a caixa que o usuário digitou.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::library::TagName;
    ///
    /// assert_eq!(TagName::new("Chefe")?.as_str(), "Chefe");
    /// # Ok::<(), daidalos_core::library::TagNameError>(())
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// A chave da unicidade sem caixa: o nome em minúsculas, a mesma conta do
    /// índice `lower(name)` do Postgres.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::library::TagName;
    ///
    /// assert_eq!(TagName::new("Masmorra")?.folded(), "masmorra");
    /// # Ok::<(), daidalos_core::library::TagNameError>(())
    /// ```
    #[must_use]
    pub fn folded(&self) -> String {
        self.0.to_lowercase()
    }
}

impl TryFrom<String> for TagName {
    type Error = TagNameError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text)
    }
}

impl From<TagName> for String {
    fn from(name: TagName) -> Self {
        name.0
    }
}

/// Nome da cópia de um mapa: `"<original> (cópia)"`, cortando o original
/// (sem espaço sobrando no fim) quando o resultado passaria de 120 caracteres.
///
/// # Examples
///
/// ```
/// use daidalos_core::library::{MapName, copy_name};
///
/// let copy = copy_name(&MapName::new("Taverna")?);
/// assert_eq!(copy.as_str(), "Taverna (cópia)");
/// # Ok::<(), daidalos_core::library::MapNameError>(())
/// ```
#[must_use]
pub fn copy_name(original: &MapName) -> MapName {
    let room = MapName::MAX_CHARS.saturating_sub(COPY_SUFFIX.chars().count());
    let kept: String = original.as_str().chars().take(room).collect();
    let text = format!("{}{COPY_SUFFIX}", kept.trim_end());
    // O original não é vazio nem começa com espaço, então o corte tem ao menos
    // um caractere e o resultado cabe em 120: o recuo nunca acontece.
    MapName::new(&text).unwrap_or_else(|_| original.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_name_accepts_80_chars_and_rejects_81() {
        assert!(FolderName::new(&"é".repeat(80)).is_ok());
        assert_eq!(
            FolderName::new(&"é".repeat(81)),
            Err(FolderNameError::Length { length: 81 })
        );
    }

    #[test]
    fn folder_name_error_cites_length_and_range() {
        let error = FolderName::new(&"a".repeat(81)).unwrap_err();
        assert_eq!(
            error.to_string(),
            "folder name must have 1..=80 characters after trimming, got 81"
        );
    }

    #[test]
    fn folder_name_trims_before_counting() {
        let padded = format!("  {}  ", "a".repeat(80));
        assert_eq!(FolderName::new(&padded).unwrap().as_str(), "a".repeat(80));
    }

    #[test]
    fn tag_name_accepts_40_chars_and_rejects_41() {
        assert!(TagName::new(&"ç".repeat(40)).is_ok());
        assert_eq!(
            TagName::new(&"ç".repeat(41)),
            Err(TagNameError::Length { length: 41 })
        );
    }

    #[test]
    fn tag_name_error_cites_length_and_range() {
        let error = TagName::new("   ").unwrap_err();
        assert_eq!(
            error.to_string(),
            "tag name must have 1..=40 characters after trimming, got 0"
        );
    }

    #[test]
    fn tag_name_trims_and_folds_to_lowercase() {
        let tag = TagName::new("  Masmorra ").unwrap();
        assert_eq!(tag.as_str(), "Masmorra");
        assert_eq!(tag.folded(), "masmorra");
    }

    #[test]
    fn tag_names_differing_only_in_case_fold_equal() {
        let lower = TagName::new("Sessão 14").unwrap();
        let upper = TagName::new("SESSÃO 14").unwrap();
        assert_ne!(lower, upper);
        assert_eq!(lower.folded(), upper.folded());
    }

    #[test]
    fn names_read_from_json_are_validated() {
        let folder: FolderName = serde_json::from_str(r#"" Estradas ""#).unwrap();
        assert_eq!(folder.as_str(), "Estradas");
        assert!(serde_json::from_str::<FolderName>(r#""""#).is_err());
        assert!(serde_json::from_str::<TagName>(&format!("\"{}\"", "a".repeat(41))).is_err());
    }

    #[test]
    fn names_write_as_plain_json_text() {
        let tag = TagName::new("Chefe").unwrap();
        assert_eq!(serde_json::to_string(&tag).unwrap(), r#""Chefe""#);
    }

    #[test]
    fn copy_name_appends_the_suffix() {
        let copy = copy_name(&MapName::new("Taverna").unwrap());
        assert_eq!(copy.as_str(), "Taverna (cópia)");
    }

    #[test]
    fn copy_name_of_120_chars_cuts_to_fit_exactly() {
        let copy = copy_name(&MapName::new(&"a".repeat(120)).unwrap());
        assert_eq!(copy.as_str().chars().count(), 120);
        assert!(copy.as_str().ends_with(" (cópia)"));
        assert!(copy.as_str().starts_with(&"a".repeat(112)));
    }

    #[test]
    fn copy_name_cut_on_a_space_leaves_no_double_space() {
        let original = format!("{} {}", "a".repeat(111), "b".repeat(8));
        let copy = copy_name(&MapName::new(&original).unwrap());
        assert_eq!(copy.as_str(), format!("{} (cópia)", "a".repeat(111)));
    }
}
