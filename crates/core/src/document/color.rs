use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Cor opaca em RGB de 8 bits, gravada no documento como texto `#rrggbb`.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::Color;
///
/// let parchment = Color::from_hex("#D9CFB8")?;
/// assert_eq!(parchment, Color::rgb(217, 207, 184));
/// assert_eq!(parchment.to_hex(), "#d9cfb8");
/// # Ok::<(), daidalos_core::document::ColorError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Color {
    red: u8,
    green: u8,
    blue: u8,
}

/// Texto que não é uma cor `#rrggbb`.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{Color, ColorError};
///
/// let refused = Color::from_hex("d9cfb8");
/// assert!(matches!(refused, Err(ColorError::InvalidHex { .. })));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ColorError {
    /// O texto não tem a forma `#rrggbb`.
    #[error("color must be #rrggbb (6 hex digits after '#'), got {text:?}")]
    InvalidHex {
        /// O texto recusado, como chegou.
        text: String,
    },
}

impl Color {
    /// Monta a cor a partir dos três canais.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::Color;
    ///
    /// assert_eq!(Color::rgb(0, 0, 0).to_hex(), "#000000");
    /// ```
    #[must_use]
    pub const fn rgb(red: u8, green: u8, blue: u8) -> Self {
        Self { red, green, blue }
    }

    /// Lê `#rrggbb` (maiúsculas ou minúsculas); recusa qualquer outra forma
    /// citando o texto.
    ///
    /// # Errors
    ///
    /// [`ColorError::InvalidHex`] quando falta o `#`, não há 6 dígitos ou algum
    /// não é hexadecimal.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::Color;
    ///
    /// assert_eq!(Color::from_hex("#ff8000")?, Color::rgb(255, 128, 0));
    /// assert!(Color::from_hex("#gg0000").is_err());
    /// # Ok::<(), daidalos_core::document::ColorError>(())
    /// ```
    pub fn from_hex(text: &str) -> Result<Self, ColorError> {
        let invalid = || ColorError::InvalidHex {
            text: text.to_owned(),
        };
        let digits = text.strip_prefix('#').ok_or_else(invalid)?;
        if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(invalid());
        }
        let channel = |start: usize| u8::from_str_radix(&digits[start..start + 2], 16);
        match (channel(0), channel(2), channel(4)) {
            (Ok(red), Ok(green), Ok(blue)) => Ok(Self::rgb(red, green, blue)),
            _ => Err(invalid()),
        }
    }

    /// Escreve a cor como `#rrggbb` em minúsculas.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::Color;
    ///
    /// assert_eq!(Color::rgb(217, 207, 184).to_hex(), "#d9cfb8");
    /// ```
    #[must_use]
    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.red, self.green, self.blue)
    }

    /// Canal vermelho.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::Color;
    ///
    /// assert_eq!(Color::rgb(217, 207, 184).red(), 217);
    /// ```
    #[must_use]
    pub const fn red(self) -> u8 {
        self.red
    }

    /// Canal verde.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::Color;
    ///
    /// assert_eq!(Color::rgb(217, 207, 184).green(), 207);
    /// ```
    #[must_use]
    pub const fn green(self) -> u8 {
        self.green
    }

    /// Canal azul.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::Color;
    ///
    /// assert_eq!(Color::rgb(217, 207, 184).blue(), 184);
    /// ```
    #[must_use]
    pub const fn blue(self) -> u8 {
        self.blue
    }
}

impl TryFrom<String> for Color {
    type Error = ColorError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::from_hex(&text)
    }
}

impl From<Color> for String {
    fn from(color: Color) -> Self {
        color.to_hex()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_hex_reads_lowercase_channels() {
        assert_eq!(Color::from_hex("#d9cfb8"), Ok(Color::rgb(217, 207, 184)));
    }

    #[test]
    fn from_hex_accepts_uppercase() {
        assert_eq!(Color::from_hex("#D9CFB8"), Ok(Color::rgb(217, 207, 184)));
    }

    #[test]
    fn from_hex_refuses_malformed_text_citing_it_and_the_shape() {
        for text in ["d9cfb8", "#d9cfb", "#gg0000", "#d9cfb8a", "", "#éé0000"] {
            let message = Color::from_hex(text).unwrap_err().to_string();
            assert!(message.contains(&format!("{text:?}")), "{message}");
            assert!(message.contains("#rrggbb"), "{message}");
        }
    }

    #[test]
    fn to_hex_writes_lowercase() {
        assert_eq!(Color::from_hex("#ABCDEF").unwrap().to_hex(), "#abcdef");
    }

    #[test]
    fn serializes_as_hex_text() {
        let json = serde_json::to_string(&Color::rgb(217, 207, 184)).unwrap();
        assert_eq!(json, "\"#d9cfb8\"");
    }

    #[test]
    fn deserializes_hex_and_refuses_invalid_text() {
        let color: Color = serde_json::from_str("\"#D9CFB8\"").unwrap();
        assert_eq!(color, Color::rgb(217, 207, 184));
        let refused = serde_json::from_str::<Color>("\"#d9cfb\"").unwrap_err();
        assert!(refused.to_string().contains("#rrggbb"), "{refused}");
    }
}
