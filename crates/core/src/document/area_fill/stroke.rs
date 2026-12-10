use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::document::Paint;

/// Espessura do contorno em células, garantida em `(0.0, 1.0]`.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::StrokeWidth;
///
/// assert_eq!(StrokeWidth::new(0.25)?.get(), 0.25);
/// assert!(StrokeWidth::new(0.0).is_err());
/// # Ok::<(), daidalos_core::document::StrokeWidthError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "f32", into = "f32")]
pub struct StrokeWidth(f32);

/// Espessura do contorno fora da faixa, citando o valor.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{StrokeWidth, StrokeWidthError};
///
/// assert_eq!(StrokeWidth::new(1.5), Err(StrokeWidthError::OutOfRange { value: 1.5 }));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Error)]
pub enum StrokeWidthError {
    /// Fora de `(0.0, 1.0]` célula, ou `NaN`.
    #[error("stroke width must be (0.0, 1.0] cells, got {value}")]
    OutOfRange {
        /// O valor recusado.
        value: f32,
    },
}

impl StrokeWidth {
    /// A espessura de um contorno recém-ligado: 0,1 célula.
    pub const DEFAULT: Self = Self(0.1);

    /// Aceita `(0.0, 1.0]` célula.
    ///
    /// # Errors
    ///
    /// [`StrokeWidthError::OutOfRange`] para `<= 0`, `> 1` ou `NaN`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::StrokeWidth;
    ///
    /// assert!(StrokeWidth::new(1.0).is_ok());
    /// assert!(StrokeWidth::new(1.01).is_err());
    /// ```
    pub fn new(value: f32) -> Result<Self, StrokeWidthError> {
        if value.is_nan() || value <= 0.0 || value > 1.0 {
            return Err(StrokeWidthError::OutOfRange { value });
        }
        Ok(Self(value))
    }

    /// A espessura em células.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::StrokeWidth;
    ///
    /// assert_eq!(StrokeWidth::DEFAULT.get(), 0.1);
    /// ```
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }
}

impl Default for StrokeWidth {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl TryFrom<f32> for StrokeWidth {
    type Error = StrokeWidthError;

    fn try_from(value: f32) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<StrokeWidth> for f32 {
    fn from(width: StrokeWidth) -> Self {
        width.get()
    }
}

/// Contorno de uma forma. Campos públicos porque cada um já é válido pelo
/// próprio tipo.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{Color, Paint, ShapeStroke, StrokeWidth};
///
/// let paint = Paint::Solid(Color::rgb(0x5b, 0x56, 0x4d));
/// let stroke = ShapeStroke { paint, width: StrokeWidth::DEFAULT };
/// assert_eq!(stroke.width.get(), 0.1);
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShapeStroke {
    /// A pintura da linha: cor ou textura.
    pub paint: Paint,
    /// A espessura, em células.
    pub width: StrokeWidth,
}
