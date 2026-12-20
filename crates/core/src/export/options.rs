use thiserror::Error;

use crate::document::LayerId;
use crate::geometry::PixelsPerCell;

/// Qualidade que o JPG e o WebP com perdas aceitam.
const QUALITY: std::ops::RangeInclusive<u8> = 1..=100;

/// Qualidade de compressão do JPG e do WebP com perdas, de 1 a 100.
///
/// # Examples
///
/// ```
/// use daidalos_core::export::Quality;
///
/// assert_eq!(Quality::new(75)?.get(), 75);
/// assert_eq!(Quality::default(), Quality::DEFAULT);
/// # Ok::<(), daidalos_core::export::QualityError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quality(u8);

/// Qualidade fora da faixa, citando o que veio.
///
/// # Examples
///
/// ```
/// use daidalos_core::export::{Quality, QualityError};
///
/// assert_eq!(Quality::new(0), Err(QualityError::OutOfRange { value: 0 }));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum QualityError {
    /// Fora de 1..=100.
    #[error("export quality must be 1..=100, got {value}")]
    OutOfRange {
        /// O valor pedido.
        value: u8,
    },
}

impl Quality {
    /// A qualidade de quem não escolheu.
    pub const DEFAULT: Self = Self(90);

    /// Aceita 1..=100.
    ///
    /// # Errors
    ///
    /// [`QualityError::OutOfRange`] citando o valor.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::export::Quality;
    ///
    /// assert!(Quality::new(100).is_ok());
    /// assert!(Quality::new(101).is_err());
    /// ```
    pub fn new(value: u8) -> Result<Self, QualityError> {
        if !QUALITY.contains(&value) {
            return Err(QualityError::OutOfRange { value });
        }
        Ok(Self(value))
    }

    /// O valor de 1 a 100.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::export::Quality;
    ///
    /// assert_eq!(Quality::DEFAULT.get(), 90);
    /// ```
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl Default for Quality {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// O formato do arquivo, com o que só ele pede.
///
/// # Examples
///
/// ```
/// use daidalos_core::export::{ImageFormat, Quality};
///
/// let format = ImageFormat::Jpeg { quality: Quality::DEFAULT };
/// assert_ne!(format, ImageFormat::Png);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    /// PNG, sem perdas.
    Png,
    /// JPG.
    Jpeg {
        /// Qualidade da compressão.
        quality: Quality,
    },
    /// WebP com perdas.
    Webp {
        /// Qualidade da compressão.
        quality: Quality,
    },
    /// WebP sem perdas.
    WebpLossless,
}

/// De onde sai o recorte da imagem.
///
/// # Examples
///
/// ```
/// use daidalos_core::export::AreaChoice;
///
/// assert_ne!(AreaChoice::Content, AreaChoice::Marked);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AreaChoice {
    /// A caixa do que está desenhado nas camadas escolhidas, com 1 célula de borda.
    Content,
    /// A área de exportação marcada no mapa.
    Marked,
}

/// O que o usuário escolheu para uma exportação.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::LayerId;
/// use daidalos_core::export::{AreaChoice, ExportOptions, ImageFormat};
/// use daidalos_core::geometry::PixelsPerCell;
///
/// let options = ExportOptions {
///     format: ImageFormat::Png,
///     pixels_per_cell: PixelsPerCell::DEFAULT,
///     layers: vec![LayerId::FIRST],
///     grid: true,
///     lighting: true,
///     token_layers: Vec::new(),
///     area: AreaChoice::Content,
/// };
/// assert_eq!(options.layers, [LayerId::FIRST]);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct ExportOptions {
    /// Formato do arquivo.
    pub format: ImageFormat,
    /// Quantos pixels cada célula ocupa.
    pub pixels_per_cell: PixelsPerCell,
    /// As camadas que entram na imagem, visíveis ou não no editor.
    pub layers: Vec<LayerId>,
    /// Camadas de Objetos que viram tokens no `.lkmap`; a imagem não usa.
    pub token_layers: Vec<LayerId>,
    /// Desenhar o grid.
    pub grid: bool,
    /// Desenhar a escuridão e as luzes.
    pub lighting: bool,
    /// O recorte.
    pub area: AreaChoice,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_accepts_both_ends_of_the_range() {
        for value in [1, 100] {
            assert_eq!(Quality::new(value).map(Quality::get), Ok(value));
        }
    }

    #[test]
    fn quality_outside_the_range_is_refused_citing_the_value() {
        for value in [0, 101, 255] {
            let message = Quality::new(value).unwrap_err().to_string();
            assert_eq!(
                message,
                format!("export quality must be 1..=100, got {value}")
            );
        }
    }

    #[test]
    fn default_quality_is_90() {
        assert_eq!(Quality::default().get(), 90);
    }
}
