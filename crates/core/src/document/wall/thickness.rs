use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Espessura da parede em células, garantida em `(0.0, 1.0]`.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::WallThickness;
///
/// assert_eq!(WallThickness::new(0.35)?.get(), 0.35);
/// assert!(WallThickness::new(0.0).is_err());
/// # Ok::<(), daidalos_core::document::WallThicknessError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "f32", into = "f32")]
pub struct WallThickness(f32);

/// Espessura da parede fora da faixa, citando o valor.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{WallThickness, WallThicknessError};
///
/// assert_eq!(WallThickness::new(1.5), Err(WallThicknessError::OutOfRange { value: 1.5 }));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Error)]
pub enum WallThicknessError {
    /// Fora de `(0.0, 1.0]` célula, ou `NaN`.
    #[error("wall thickness must be (0.0, 1.0] cells, got {value}")]
    OutOfRange {
        /// O valor recusado.
        value: f32,
    },
}

impl WallThickness {
    /// A espessura de uma parede nova: 0,2 célula.
    pub const DEFAULT: Self = Self(0.2);

    /// Aceita `(0.0, 1.0]` célula.
    ///
    /// # Errors
    ///
    /// [`WallThicknessError::OutOfRange`] para `<= 0`, `> 1` ou `NaN`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::WallThickness;
    ///
    /// assert!(WallThickness::new(1.0).is_ok());
    /// assert!(WallThickness::new(1.01).is_err());
    /// ```
    pub fn new(value: f32) -> Result<Self, WallThicknessError> {
        if value.is_nan() || value <= 0.0 || value > 1.0 {
            return Err(WallThicknessError::OutOfRange { value });
        }
        Ok(Self(value))
    }

    /// A espessura em células.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::WallThickness;
    ///
    /// assert_eq!(WallThickness::DEFAULT.get(), 0.2);
    /// ```
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }
}

impl Default for WallThickness {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl TryFrom<f32> for WallThickness {
    type Error = WallThicknessError;

    fn try_from(value: f32) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<WallThickness> for f32 {
    fn from(thickness: WallThickness) -> Self {
        thickness.get()
    }
}
