use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Nome da camada: sem espaço nas pontas, com 1..=80 caracteres.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::LayerName;
///
/// assert_eq!(LayerName::new("  Água do poço ")?.as_str(), "Água do poço");
/// assert!(LayerName::new("   ").is_err());
/// # Ok::<(), daidalos_core::document::LayerNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct LayerName(pub(super) String);

/// Nome de camada fora da faixa, citando o tamanho depois do trim.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{LayerName, LayerNameError};
///
/// assert_eq!(LayerName::new(""), Err(LayerNameError::Length { length: 0 }));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum LayerNameError {
    /// Fora de 1..=80 caracteres depois de tirar o espaço das pontas.
    #[error("layer name must have 1..={max} characters after trimming, got {length}", max = LayerName::MAX_CHARS)]
    Length {
        /// Quantos caracteres (`char`) sobraram depois do trim.
        length: usize,
    },
}

impl LayerName {
    /// Tamanho máximo, em `char`, depois do trim.
    pub const MAX_CHARS: usize = 80;

    /// Tira o espaço das pontas e aceita 1..=80 caracteres.
    ///
    /// # Errors
    ///
    /// [`LayerNameError::Length`] quando sobra nada ou mais de 80 `char`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::LayerName;
    ///
    /// assert!(LayerName::new(&"é".repeat(80)).is_ok());
    /// assert!(LayerName::new(&"a".repeat(81)).is_err());
    /// ```
    pub fn new(text: &str) -> Result<Self, LayerNameError> {
        let trimmed = text.trim();
        let length = trimmed.chars().count();
        if !(1..=Self::MAX_CHARS).contains(&length) {
            return Err(LayerNameError::Length { length });
        }
        Ok(Self(trimmed.to_owned()))
    }

    /// O nome, já sem espaço nas pontas.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::LayerName;
    ///
    /// assert_eq!(LayerName::new("Chão")?.as_str(), "Chão");
    /// # Ok::<(), daidalos_core::document::LayerNameError>(())
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for LayerName {
    type Error = LayerNameError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text)
    }
}

impl From<LayerName> for String {
    fn from(name: LayerName) -> Self {
        name.0
    }
}
