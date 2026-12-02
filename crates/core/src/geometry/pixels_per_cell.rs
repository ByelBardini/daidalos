use thiserror::Error;

/// Quantos pixels de tela uma célula ocupa: o zoom do editor. Garantido em
/// `10..=400`; `70` é o 100 %.
///
/// # Examples
///
/// ```
/// use daidalos_core::geometry::PixelsPerCell;
///
/// assert_eq!(PixelsPerCell::new(70.0)?, PixelsPerCell::DEFAULT);
/// assert_eq!(PixelsPerCell::clamped(1000.0), PixelsPerCell::MAX);
/// # Ok::<(), daidalos_core::geometry::PixelsPerCellError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct PixelsPerCell(f32);

/// Pixels por célula fora de `10..=400`, citando o valor.
///
/// # Examples
///
/// ```
/// use daidalos_core::geometry::PixelsPerCell;
///
/// let refused = PixelsPerCell::new(9.9).unwrap_err();
/// assert_eq!(refused.to_string(), "pixels per cell must be 10..=400, got 9.9");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Error)]
pub enum PixelsPerCellError {
    /// Valor fora de `10..=400` (ou `NaN`).
    #[error("pixels per cell must be 10..=400, got {value}")]
    OutOfRange {
        /// O valor recusado.
        value: f32,
    },
}

impl PixelsPerCell {
    /// Zoom mínimo: 10 px por célula.
    pub const MIN: Self = Self(10.0);
    /// Zoom máximo: 400 px por célula.
    pub const MAX: Self = Self(400.0);
    /// O 100 % do editor: 70 px por célula.
    pub const DEFAULT: Self = Self(70.0);

    /// Aceita `10..=400`; recusa o resto (e `NaN`) citando o valor.
    ///
    /// # Errors
    ///
    /// [`PixelsPerCellError::OutOfRange`] fora da faixa.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::PixelsPerCell;
    ///
    /// assert!(PixelsPerCell::new(400.0).is_ok());
    /// assert!(PixelsPerCell::new(400.1).is_err());
    /// ```
    pub fn new(value: f32) -> Result<Self, PixelsPerCellError> {
        if !(Self::MIN.0..=Self::MAX.0).contains(&value) {
            return Err(PixelsPerCellError::OutOfRange { value });
        }
        Ok(Self(value))
    }

    /// Traz qualquer valor para dentro de `10..=400`, para o zoom da roda que
    /// passa do limite. `NaN` vira o mínimo.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::PixelsPerCell;
    ///
    /// assert_eq!(PixelsPerCell::clamped(1.0), PixelsPerCell::MIN);
    /// ```
    #[must_use]
    pub fn clamped(value: f32) -> Self {
        if value.is_nan() {
            return Self::MIN;
        }
        Self(value.clamp(Self::MIN.0, Self::MAX.0))
    }

    /// O valor em pixels.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::PixelsPerCell;
    ///
    /// assert_eq!(PixelsPerCell::DEFAULT.get(), 70.0);
    /// ```
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }
}

impl Default for PixelsPerCell {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_accepts_the_closed_range() {
        for value in [10.0, 70.0, 400.0] {
            assert_eq!(PixelsPerCell::new(value).map(PixelsPerCell::get), Ok(value));
        }
    }

    #[test]
    fn new_refuses_out_of_range_with_the_exact_message() {
        for (value, shown) in [(9.9, "9.9"), (400.1, "400.1"), (f32::NAN, "NaN")] {
            let message = PixelsPerCell::new(value).unwrap_err().to_string();
            assert_eq!(
                message,
                format!("pixels per cell must be 10..=400, got {shown}")
            );
        }
    }

    #[test]
    fn default_is_seventy() {
        assert_eq!(PixelsPerCell::DEFAULT, PixelsPerCell::new(70.0).unwrap());
        assert_eq!(PixelsPerCell::default(), PixelsPerCell::DEFAULT);
    }

    #[test]
    fn clamped_pulls_values_into_range() {
        assert_eq!(
            PixelsPerCell::clamped(1000.0),
            PixelsPerCell::new(400.0).unwrap()
        );
        assert_eq!(
            PixelsPerCell::clamped(1.0),
            PixelsPerCell::new(10.0).unwrap()
        );
        assert_eq!(
            PixelsPerCell::clamped(55.5),
            PixelsPerCell::new(55.5).unwrap()
        );
    }

    #[test]
    fn clamped_turns_nan_into_the_minimum() {
        assert_eq!(PixelsPerCell::clamped(f32::NAN), PixelsPerCell::MIN);
    }
}
