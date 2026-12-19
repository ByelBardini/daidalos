use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Identificador de uma textura do pacote inicial (`pedra-lisa`).
///
/// # Examples
///
/// ```
/// use daidalos_core::document::TextureId;
///
/// let id = TextureId::new("pedra-lisa")?;
/// assert_eq!(id.as_str(), "pedra-lisa");
/// assert!(TextureId::new("Pedra Lisa").is_err());
/// # Ok::<(), daidalos_core::document::TextureError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct TextureId(String);

/// Hash sha-256 do arquivo de uma textura enviada: 64 dígitos hexadecimais
/// minúsculos.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::ContentHash;
///
/// let hash = ContentHash::from_hex(&"AB".repeat(32))?;
/// assert_eq!(hash.as_str(), "ab".repeat(32));
/// assert!(ContentHash::from_hex("abc").is_err());
/// # Ok::<(), daidalos_core::document::TextureError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ContentHash(String);

/// Tamanho de um ladrilho da textura em células, garantido em `0.25..=8.0`.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::TextureScale;
///
/// assert_eq!(TextureScale::new(0.25)?.get(), 0.25);
/// assert_eq!(TextureScale::DEFAULT.get(), 2.0);
/// assert!(TextureScale::new(8.01).is_err());
/// # Ok::<(), daidalos_core::document::TextureError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "f32", into = "f32")]
pub struct TextureScale(f32);

/// Deslocamento do ladrilho em células, cada eixo em `-8..=8`; o padrão é zero.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::TextureOffset;
///
/// let offset = TextureOffset::new(0.5, -1.0)?;
/// assert_eq!((offset.x(), offset.y()), (0.5, -1.0));
/// assert_eq!(serde_json::to_string(&offset)?, "[0.5,-1.0]");
/// assert!(TextureOffset::new(8.5, 0.0).is_err());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(try_from = "[f32; 2]", into = "[f32; 2]")]
pub struct TextureOffset {
    x: f32,
    y: f32,
}

/// Valor de textura recusado, citando o valor e a regra.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{TextureError, TextureScale};
///
/// assert_eq!(
///     TextureScale::new(99.0),
///     Err(TextureError::ScaleOutOfRange { value: 99.0 })
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Error)]
pub enum TextureError {
    /// Id fora de 1..=40 caracteres de `a-z`, `0-9` e `-`.
    #[error("texture id must be 1..=40 chars of a-z, 0-9 or '-', got {text:?}")]
    InvalidId {
        /// O texto recusado, como chegou.
        text: String,
    },
    /// Hash que não tem 64 dígitos hexadecimais.
    #[error("content hash must be 64 hex digits (sha-256), got {text:?}")]
    InvalidHash {
        /// O texto recusado, como chegou.
        text: String,
    },
    /// Escala fora de `0.25..=8.0` (ou `NaN`).
    #[error("texture scale must be 0.25..=8.0 cells per tile, got {value}")]
    ScaleOutOfRange {
        /// O valor recusado.
        value: f32,
    },
    /// Deslocamento com um eixo fora de `-8..=8` (ou `NaN`).
    #[error("texture offset must be -8..=8 cells per axis, got {value}")]
    OffsetOutOfRange {
        /// O eixo recusado.
        value: f32,
    },
}

/// De onde vem a imagem de uma textura: o pacote embutido ou um arquivo
/// enviado pelo usuário, achado pelo hash.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{TextureId, TextureRef};
///
/// let texture = TextureRef::Builtin { id: TextureId::new("pedra-lisa")? };
/// assert_eq!(
///     serde_json::to_string(&texture)?,
///     r#"{"kind":"builtin","id":"pedra-lisa"}"#
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum TextureRef {
    /// Textura do pacote inicial.
    Builtin {
        /// Id da textura no pacote.
        id: TextureId,
    },
    /// Textura enviada, guardada no cache local pelo hash.
    Upload {
        /// Hash sha-256 do arquivo.
        hash: ContentHash,
    },
}

impl TextureId {
    /// Maior número de caracteres de um id.
    pub const MAX_CHARS: usize = 40;

    /// Aceita 1..=40 caracteres de `a-z`, `0-9` e `-`.
    ///
    /// # Errors
    ///
    /// [`TextureError::InvalidId`] citando o texto.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::TextureId;
    ///
    /// assert!(TextureId::new("madeira-2").is_ok());
    /// assert!(TextureId::new("").is_err());
    /// ```
    pub fn new(text: impl Into<String>) -> Result<Self, TextureError> {
        let text = text.into();
        let valid_char =
            |letter: char| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '-';
        let length = text.chars().count();
        if length == 0 || length > Self::MAX_CHARS || !text.chars().all(valid_char) {
            return Err(TextureError::InvalidId { text });
        }
        Ok(Self(text))
    }

    /// O id como texto.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::TextureId;
    ///
    /// assert_eq!(TextureId::new("areia")?.as_str(), "areia");
    /// # Ok::<(), daidalos_core::document::TextureError>(())
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for TextureId {
    type Error = TextureError;

    fn try_from(text: String) -> Result<Self, TextureError> {
        Self::new(text)
    }
}

impl From<TextureId> for String {
    fn from(id: TextureId) -> Self {
        id.0
    }
}

impl ContentHash {
    /// Aceita 64 dígitos hexadecimais; maiúsculos viram minúsculos.
    ///
    /// # Errors
    ///
    /// [`TextureError::InvalidHash`] citando o texto como chegou.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::ContentHash;
    ///
    /// assert!(ContentHash::from_hex(&"0f".repeat(32)).is_ok());
    /// assert!(ContentHash::from_hex(&"g".repeat(64)).is_err());
    /// ```
    pub fn from_hex(text: &str) -> Result<Self, TextureError> {
        if text.len() != 64 || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(TextureError::InvalidHash {
                text: text.to_owned(),
            });
        }
        Ok(Self(text.to_ascii_lowercase()))
    }

    /// Os 64 dígitos em minúsculas.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::ContentHash;
    ///
    /// assert_eq!(ContentHash::from_hex(&"a".repeat(64))?.as_str().len(), 64);
    /// # Ok::<(), daidalos_core::document::TextureError>(())
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ContentHash {
    type Error = TextureError;

    fn try_from(text: String) -> Result<Self, TextureError> {
        Self::from_hex(&text)
    }
}

impl From<ContentHash> for String {
    fn from(hash: ContentHash) -> Self {
        hash.0
    }
}

impl TextureScale {
    /// Escala padrão: 2 células por ladrilho.
    pub const DEFAULT: Self = Self(2.0);

    /// Aceita `0.25..=8.0`; recusa o resto (e `NaN`) citando o valor.
    ///
    /// # Errors
    ///
    /// [`TextureError::ScaleOutOfRange`] fora da faixa.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::TextureScale;
    ///
    /// assert!(TextureScale::new(8.0).is_ok());
    /// assert!(TextureScale::new(f32::NAN).is_err());
    /// ```
    pub fn new(value: f32) -> Result<Self, TextureError> {
        if !(0.25..=8.0).contains(&value) {
            return Err(TextureError::ScaleOutOfRange { value });
        }
        Ok(Self(value))
    }

    /// O valor em células por ladrilho.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::TextureScale;
    ///
    /// assert_eq!(TextureScale::DEFAULT.get(), 2.0);
    /// ```
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }
}

impl Default for TextureScale {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl TryFrom<f32> for TextureScale {
    type Error = TextureError;

    fn try_from(value: f32) -> Result<Self, TextureError> {
        Self::new(value)
    }
}

impl From<TextureScale> for f32 {
    fn from(scale: TextureScale) -> Self {
        scale.0
    }
}

impl TextureOffset {
    /// O maior deslocamento em cada sentido, em células.
    pub const MAX: f32 = 8.0;

    /// Aceita `-8..=8` em cada eixo.
    ///
    /// # Errors
    ///
    /// [`TextureError::OffsetOutOfRange`] citando o eixo recusado (`NaN` também).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::TextureOffset;
    ///
    /// assert!(TextureOffset::new(-8.0, 8.0).is_ok());
    /// assert!(TextureOffset::new(0.0, f32::NAN).is_err());
    /// ```
    pub fn new(x: f32, y: f32) -> Result<Self, TextureError> {
        for value in [x, y] {
            if !(-Self::MAX..=Self::MAX).contains(&value) {
                return Err(TextureError::OffsetOutOfRange { value });
            }
        }
        Ok(Self { x, y })
    }

    /// Células para a direita.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::TextureOffset;
    ///
    /// assert_eq!(TextureOffset::default().x(), 0.0);
    /// ```
    #[must_use]
    pub const fn x(self) -> f32 {
        self.x
    }

    /// Células para baixo.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::TextureOffset;
    ///
    /// assert_eq!(TextureOffset::default().y(), 0.0);
    /// ```
    #[must_use]
    pub const fn y(self) -> f32 {
        self.y
    }
}

impl TryFrom<[f32; 2]> for TextureOffset {
    type Error = TextureError;

    fn try_from([x, y]: [f32; 2]) -> Result<Self, TextureError> {
        Self::new(x, y)
    }
}

impl From<TextureOffset> for [f32; 2] {
    fn from(offset: TextureOffset) -> Self {
        [offset.x, offset.y]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_accepts_slug_and_refuses_uppercase_space_and_empty() {
        assert!(TextureId::new("pedra-lisa").is_ok());
        let refused = TextureId::new("Pedra Lisa").unwrap_err();
        assert_eq!(
            refused.to_string(),
            r#"texture id must be 1..=40 chars of a-z, 0-9 or '-', got "Pedra Lisa""#
        );
        assert!(TextureId::new("").is_err());
        assert!(TextureId::new("a".repeat(41)).is_err());
        assert!(TextureId::new("a".repeat(40)).is_ok());
    }

    #[test]
    fn hash_normalizes_uppercase_and_refuses_wrong_length_or_digit() {
        let upper = "AB".repeat(32);
        assert_eq!(
            ContentHash::from_hex(&upper).unwrap().as_str(),
            "ab".repeat(32)
        );
        let short = "a".repeat(63);
        assert_eq!(
            ContentHash::from_hex(&short).unwrap_err().to_string(),
            format!("content hash must be 64 hex digits (sha-256), got {short:?}")
        );
        assert!(ContentHash::from_hex(&format!("{}g", "a".repeat(63))).is_err());
    }

    #[test]
    fn scale_bounds_are_inclusive_and_nan_is_refused() {
        assert!(TextureScale::new(0.25).is_ok());
        assert!(TextureScale::new(8.0).is_ok());
        assert!(TextureScale::new(0.24).is_err());
        assert!(TextureScale::new(8.01).is_err());
        let refused = TextureScale::new(f32::NAN).unwrap_err();
        assert_eq!(
            refused.to_string(),
            "texture scale must be 0.25..=8.0 cells per tile, got NaN"
        );
        assert_eq!(TextureScale::DEFAULT.get(), 2.0);
    }

    #[test]
    fn offset_bounds_are_inclusive_on_both_axes() {
        let kept = TextureOffset::new(-8.0, 8.0).unwrap();
        assert_eq!((kept.x(), kept.y()), (-8.0, 8.0));
        assert_eq!(
            TextureOffset::default(),
            TextureOffset::new(0.0, 0.0).unwrap()
        );
    }

    #[test]
    fn offset_out_of_range_or_nan_is_refused_citing_the_axis() {
        const CASES: [(f32, f32, &str); 4] = [
            (8.5, 0.0, "8.5"),
            (0.0, -8.5, "-8.5"),
            (f32::NAN, 0.0, "NaN"),
            (0.0, f32::INFINITY, "inf"),
        ];
        for (x, y, cited) in CASES {
            let refused = TextureOffset::new(x, y).unwrap_err().to_string();
            let expected = format!("texture offset must be -8..=8 cells per axis, got {cited}");
            assert_eq!(refused, expected, "({x}, {y})");
        }
    }

    #[test]
    fn offset_out_of_range_in_json_fails_to_read() {
        assert!(serde_json::from_str::<TextureOffset>("[8.5,0]").is_err());
    }

    #[test]
    fn builtin_and_upload_round_trip_in_json() {
        let builtin = TextureRef::Builtin {
            id: TextureId::new("pedra-lisa").unwrap(),
        };
        let json = serde_json::to_string(&builtin).unwrap();
        assert_eq!(json, r#"{"kind":"builtin","id":"pedra-lisa"}"#);
        assert_eq!(serde_json::from_str::<TextureRef>(&json).unwrap(), builtin);

        let hash = "ab".repeat(32);
        let upload = TextureRef::Upload {
            hash: ContentHash::from_hex(&hash).unwrap(),
        };
        let json = serde_json::to_string(&upload).unwrap();
        assert_eq!(json, format!(r#"{{"kind":"upload","hash":"{hash}"}}"#));
        assert_eq!(serde_json::from_str::<TextureRef>(&json).unwrap(), upload);
    }

    #[test]
    fn json_with_unknown_field_kind_or_bad_value_fails() {
        let unknown_field = r#"{"kind":"builtin","id":"areia","extra":1}"#;
        assert!(serde_json::from_str::<TextureRef>(unknown_field).is_err());
        assert!(serde_json::from_str::<TextureRef>(r#"{"kind":"url","id":"a"}"#).is_err());
        assert!(serde_json::from_str::<TextureRef>(r#"{"kind":"builtin","id":"A B"}"#).is_err());
        assert!(serde_json::from_str::<TextureScale>("99").is_err());
        assert_eq!(
            serde_json::from_str::<TextureScale>("2").unwrap().get(),
            2.0
        );
    }
}
