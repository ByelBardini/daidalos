//! A tinta de um objeto: cor multiplicada por canal, com intensidade. A única
//! conta de tinta do projeto: o render e o viewport usam os fatores daqui.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::color::Color;

/// Intensidade da tinta, garantida em `0.01..=1.0` (1 % a 100 %). Sem tinta é
/// `None` no objeto, nunca intensidade 0.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::TintStrength;
///
/// assert_eq!(TintStrength::new(0.6)?.get(), 0.6);
/// assert!(TintStrength::new(0.0).is_err());
/// # Ok::<(), daidalos_core::document::TintStrengthError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "f32", into = "f32")]
pub struct TintStrength(f32);

/// Intensidade fora da faixa, citando o valor.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{TintStrength, TintStrengthError};
///
/// assert_eq!(TintStrength::new(2.0), Err(TintStrengthError::OutOfRange { value: 2.0 }));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Error)]
pub enum TintStrengthError {
    /// Fora de `0.01..=1.0`, ou `NaN`.
    #[error("tint strength must be 0.01..=1.0, got {value}")]
    OutOfRange {
        /// O valor recusado.
        value: f32,
    },
}

impl TintStrength {
    /// Aceita `0.01..=1.0`.
    ///
    /// # Errors
    ///
    /// [`TintStrengthError::OutOfRange`] fora da faixa (e para `NaN`).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::TintStrength;
    ///
    /// assert!(TintStrength::new(1.0).is_ok());
    /// assert!(TintStrength::new(1.01).is_err());
    /// ```
    pub fn new(value: f32) -> Result<Self, TintStrengthError> {
        if !(0.01..=1.0).contains(&value) {
            return Err(TintStrengthError::OutOfRange { value });
        }
        Ok(Self(value))
    }

    /// A intensidade, de `0.01` a `1.0`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::TintStrength;
    ///
    /// assert_eq!(TintStrength::new(1.0)?.get(), 1.0);
    /// # Ok::<(), daidalos_core::document::TintStrengthError>(())
    /// ```
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }
}

impl TryFrom<f32> for TintStrength {
    type Error = TintStrengthError;

    fn try_from(value: f32) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<TintStrength> for f32 {
    fn from(strength: TintStrength) -> Self {
        strength.0
    }
}

/// A tinta de um objeto. Multiplica cada canal da imagem por
/// `1 − intensidade + intensidade × cor / 255`; a transparência não muda.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{Color, Tint, TintStrength};
///
/// let red = Tint { color: Color::rgb(255, 0, 0), strength: TintStrength::new(1.0)? };
/// assert_eq!(red.apply([255, 255, 255]), [255, 0, 0]);
/// # Ok::<(), daidalos_core::document::TintStrengthError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tint {
    /// A cor da tinta.
    pub color: Color,
    /// Quanto a cor pesa.
    pub strength: TintStrength,
}

impl Tint {
    /// Por quanto cada canal (vermelho, verde, azul) é multiplicado, em `0.0..=1.0`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{Color, Tint, TintStrength};
    ///
    /// let red = Tint { color: Color::rgb(255, 0, 0), strength: TintStrength::new(0.5)? };
    /// assert_eq!(red.factors(), [1.0, 0.5, 0.5]);
    /// # Ok::<(), daidalos_core::document::TintStrengthError>(())
    /// ```
    #[must_use]
    pub fn factors(self) -> [f32; 3] {
        let strength = self.strength.get();
        let color = [self.color.red(), self.color.green(), self.color.blue()];
        color.map(|channel| 1.0 - strength + strength * f32::from(channel) / 255.0)
    }

    /// A cor `[r, g, b]` tingida, arredondada.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{Color, Tint, TintStrength};
    ///
    /// let red = Tint { color: Color::rgb(255, 0, 0), strength: TintStrength::new(0.5)? };
    /// assert_eq!(red.apply([255, 255, 255]), [255, 128, 128]);
    /// # Ok::<(), daidalos_core::document::TintStrengthError>(())
    /// ```
    #[must_use]
    pub fn apply(self, channels: [u8; 3]) -> [u8; 3] {
        let [red, green, blue] = self.factors();
        [
            scaled(channels[0], red),
            scaled(channels[1], green),
            scaled(channels[2], blue),
        ]
    }
}

/// Um canal multiplicado por um fator de `0.0..=1.0`, arredondado.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "canal x fator em 0..=1 fica em 0..=255 depois do arredondamento"
)]
fn scaled(channel: u8, factor: f32) -> u8 {
    (f32::from(channel) * factor).round().clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tint(color: (u8, u8, u8), strength: f32) -> Tint {
        Tint {
            color: Color::rgb(color.0, color.1, color.2),
            strength: TintStrength::new(strength).unwrap(),
        }
    }

    #[test]
    fn full_red_on_white_keeps_only_the_red_channel() {
        assert_eq!(tint((255, 0, 0), 1.0).apply([255; 3]), [255, 0, 0]);
    }

    #[test]
    fn half_red_on_white_halves_the_other_channels_rounding_up() {
        assert_eq!(tint((255, 0, 0), 0.5).apply([255; 3]), [255, 128, 128]);
    }

    #[test]
    fn each_channel_multiplies_by_its_own_factor() {
        let blue = tint((51, 102, 255), 1.0);
        assert_eq!(blue.apply([200, 100, 40]), [40, 40, 40]);
    }

    #[test]
    fn factors_mix_the_color_with_white_by_the_strength() {
        let got = tint((0, 51, 255), 0.5).factors();
        for (got, expected) in got.into_iter().zip([0.5, 0.6, 1.0]) {
            assert!((got - expected).abs() < 1e-6, "{got} != {expected}");
        }
    }

    #[test]
    fn black_stays_black() {
        assert_eq!(tint((74, 127, 208), 1.0).apply([0; 3]), [0; 3]);
    }

    #[test]
    fn strength_accepts_both_ends_of_the_range() {
        for value in [0.01, 1.0] {
            assert_eq!(TintStrength::new(value).map(TintStrength::get), Ok(value));
        }
    }

    #[test]
    fn strength_outside_the_range_is_refused_citing_value_and_range() {
        for (value, cited) in [(0.0, "got 0"), (1.01, "got 1.01"), (f32::NAN, "got NaN")] {
            let message = TintStrength::new(value).unwrap_err().to_string();
            assert!(message.contains(cited), "{message}");
            assert!(message.contains("0.01..=1.0"), "{message}");
        }
    }

    #[test]
    fn tint_round_trips_as_color_text_and_strength_number() {
        let json = r##"{"color":"#4a7fd0","strength":0.6}"##;
        let blue = tint((0x4a, 0x7f, 0xd0), 0.6);
        assert_eq!(serde_json::to_string(&blue).unwrap(), json);
        assert_eq!(serde_json::from_str::<Tint>(json).unwrap(), blue);
    }

    #[test]
    fn unknown_field_and_zero_strength_fail_to_read() {
        for (json, cited) in [
            (
                r##"{"color":"#4a7fd0","strength":0.6,"mode":"add"}"##,
                "mode",
            ),
            (r##"{"color":"#4a7fd0","strength":0}"##, "got 0"),
        ] {
            let refused = serde_json::from_str::<Tint>(json).unwrap_err();
            assert!(refused.to_string().contains(cited), "{refused}");
        }
    }
}
