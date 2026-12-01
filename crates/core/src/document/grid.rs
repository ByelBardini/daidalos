use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::color::Color;

/// Fundo padrão de um mapa novo: o pergaminho `#d9cfb8`, claro dentro da
/// moldura escura do editor.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{Color, MAP_BACKGROUND_DEFAULT};
///
/// assert_eq!(MAP_BACKGROUND_DEFAULT, Color::rgb(0xd9, 0xcf, 0xb8));
/// ```
pub const MAP_BACKGROUND_DEFAULT: Color = Color::rgb(0xd9, 0xcf, 0xb8);

/// Valor de opacidade, garantido em `0.0..=1.0`.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::Opacity;
///
/// assert_eq!(Opacity::new(0.25)?.get(), 0.25);
/// assert!(Opacity::new(1.01).is_err());
/// # Ok::<(), daidalos_core::document::GridError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "f32", into = "f32")]
pub struct Opacity(f32);

/// Espessura da linha do grid em células, garantida em `(0.0, 0.5]`.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::GridThickness;
///
/// assert_eq!(GridThickness::new(0.02)?.get(), 0.02);
/// assert!(GridThickness::new(0.0).is_err());
/// # Ok::<(), daidalos_core::document::GridError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "f32", into = "f32")]
pub struct GridThickness(f32);

/// Valor do grid fora da faixa, citando o valor e a faixa esperada.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{GridError, Opacity};
///
/// assert_eq!(Opacity::new(-0.1), Err(GridError::OpacityOutOfRange { value: -0.1 }));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Error)]
pub enum GridError {
    /// Opacidade fora de `0.0..=1.0` (ou `NaN`).
    #[error("opacity must be 0.0..=1.0, got {value}")]
    OpacityOutOfRange {
        /// O valor recusado.
        value: f32,
    },
    /// Espessura fora de `(0.0, 0.5]` célula (ou `NaN`).
    #[error("grid thickness must be (0.0, 0.5] cells, got {value}")]
    ThicknessOutOfRange {
        /// O valor recusado.
        value: f32,
    },
}

/// Como a linha do grid é traçada.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::GridLineStyle;
///
/// assert_eq!(GridLineStyle::default(), GridLineStyle::Line);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridLineStyle {
    /// Linha contínua.
    #[default]
    Line,
    /// Linha pontilhada.
    Dotted,
}

/// Aparência do grid de um mapa. Cada campo já é válido pelo próprio tipo,
/// então a struct inteira é válida.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{GridLineStyle, GridSettings};
///
/// let grid = GridSettings::default();
/// assert_eq!(grid.color.to_hex(), "#000000");
/// assert_eq!(grid.style, GridLineStyle::Line);
/// assert!(grid.visible);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GridSettings {
    /// Cor da linha.
    pub color: Color,
    /// Opacidade da linha.
    pub opacity: Opacity,
    /// Espessura da linha, em células.
    pub thickness: GridThickness,
    /// Traçado da linha.
    pub style: GridLineStyle,
    /// Se o grid aparece no editor e na exportação.
    pub visible: bool,
}

impl Opacity {
    /// Aceita `0.0..=1.0`; recusa o resto (e `NaN`) citando o valor.
    ///
    /// # Errors
    ///
    /// [`GridError::OpacityOutOfRange`] fora da faixa.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::Opacity;
    ///
    /// assert!(Opacity::new(1.0).is_ok());
    /// assert!(Opacity::new(f32::NAN).is_err());
    /// ```
    pub fn new(value: f32) -> Result<Self, GridError> {
        if !(0.0..=1.0).contains(&value) {
            return Err(GridError::OpacityOutOfRange { value });
        }
        Ok(Self(value))
    }

    /// O valor em `0.0..=1.0`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::Opacity;
    ///
    /// assert_eq!(Opacity::new(0.5)?.get(), 0.5);
    /// # Ok::<(), daidalos_core::document::GridError>(())
    /// ```
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }
}

impl GridThickness {
    /// Aceita `(0.0, 0.5]` célula; recusa o resto (e `NaN`) citando o valor.
    ///
    /// # Errors
    ///
    /// [`GridError::ThicknessOutOfRange`] fora da faixa.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::GridThickness;
    ///
    /// assert!(GridThickness::new(0.5).is_ok());
    /// assert!(GridThickness::new(0.6).is_err());
    /// ```
    pub fn new(value: f32) -> Result<Self, GridError> {
        if !(value > 0.0 && value <= 0.5) {
            return Err(GridError::ThicknessOutOfRange { value });
        }
        Ok(Self(value))
    }

    /// A espessura em células.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::GridThickness;
    ///
    /// assert_eq!(GridThickness::new(0.1)?.get(), 0.1);
    /// # Ok::<(), daidalos_core::document::GridError>(())
    /// ```
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }
}

impl Default for GridSettings {
    /// Preto a 25 %, 0,02 célula, linha contínua, visível.
    fn default() -> Self {
        Self {
            color: Color::rgb(0, 0, 0),
            opacity: Opacity(0.25),
            thickness: GridThickness(0.02),
            style: GridLineStyle::Line,
            visible: true,
        }
    }
}

impl TryFrom<f32> for Opacity {
    type Error = GridError;

    fn try_from(value: f32) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<Opacity> for f32 {
    fn from(opacity: Opacity) -> Self {
        opacity.0
    }
}

impl TryFrom<f32> for GridThickness {
    type Error = GridError;

    fn try_from(value: f32) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<GridThickness> for f32 {
    fn from(thickness: GridThickness) -> Self {
        thickness.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEFAULT_JSON: &str =
        r##"{"color":"#000000","opacity":0.25,"thickness":0.02,"style":"line","visible":true}"##;

    #[test]
    fn opacity_accepts_the_closed_unit_range() {
        for value in [0.0, 0.25, 1.0] {
            assert_eq!(Opacity::new(value).map(Opacity::get), Ok(value));
        }
    }

    #[test]
    fn opacity_refuses_out_of_range_citing_value_and_range() {
        for value in [-0.1, 1.01] {
            let message = Opacity::new(value).unwrap_err().to_string();
            assert!(message.contains(&value.to_string()), "{message}");
            assert!(message.contains("0.0..=1.0"), "{message}");
        }
    }

    #[test]
    fn opacity_refuses_nan() {
        let message = Opacity::new(f32::NAN).unwrap_err().to_string();
        assert!(message.contains("NaN"), "{message}");
    }

    #[test]
    fn thickness_refuses_out_of_range_citing_value_and_range() {
        for value in [0.0, 0.6, f32::NAN] {
            let message = GridThickness::new(value).unwrap_err().to_string();
            assert!(message.contains(&value.to_string()), "{message}");
            assert!(message.contains("(0.0, 0.5]"), "{message}");
        }
    }

    #[test]
    fn thickness_accepts_the_upper_bound() {
        assert!(GridThickness::new(0.5).is_ok());
    }

    #[test]
    fn default_grid_is_black_quarter_opacity_thin_line_visible() {
        let grid = GridSettings::default();
        assert_eq!(grid.color, Color::from_hex("#000000").unwrap());
        assert_eq!(grid.opacity, Opacity::new(0.25).unwrap());
        assert_eq!(grid.thickness, GridThickness::new(0.02).unwrap());
        assert_eq!(grid.style, GridLineStyle::Line);
        assert!(grid.visible);
    }

    #[test]
    fn map_background_default_is_parchment() {
        assert_eq!(MAP_BACKGROUND_DEFAULT, Color::from_hex("#d9cfb8").unwrap());
    }

    #[test]
    fn grid_settings_round_trip_through_json() {
        let json = serde_json::to_string(&GridSettings::default()).unwrap();
        assert_eq!(json, DEFAULT_JSON);
        let back: GridSettings = serde_json::from_str(&json).unwrap();
        assert_eq!(back, GridSettings::default());
    }

    #[test]
    fn grid_settings_refuse_an_unknown_field() {
        let json = DEFAULT_JSON.replace('}', r#","snap":true}"#);
        let refused = serde_json::from_str::<GridSettings>(&json).unwrap_err();
        assert!(refused.to_string().contains("snap"), "{refused}");
    }

    #[test]
    fn grid_settings_refuse_an_out_of_range_thickness() {
        let json = DEFAULT_JSON.replace("0.02", "0.6");
        let refused = serde_json::from_str::<GridSettings>(&json).unwrap_err();
        assert!(refused.to_string().contains("0.6"), "{refused}");
    }

    #[test]
    fn dotted_style_serializes_in_snake_case() {
        let json = serde_json::to_string(&GridLineStyle::Dotted).unwrap();
        assert_eq!(json, "\"dotted\"");
    }
}
