use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Valor de iluminação fora da faixa, citando o valor e a faixa esperada.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{LightRadius, LightingError};
///
/// assert_eq!(LightRadius::new(41.0), Err(LightingError::RadiusOutOfRange { value: 41.0 }));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Error)]
pub enum LightingError {
    /// Raio fora de `0.5..=40` células, ou `NaN`.
    #[error("light radius must be 0.5..=40.0 cells, got {value}")]
    RadiusOutOfRange {
        /// O valor recusado.
        value: f32,
    },
    /// Intensidade fora de `0.05..=1`, ou `NaN`.
    #[error("light intensity must be 0.05..=1.0, got {value}")]
    IntensityOutOfRange {
        /// O valor recusado.
        value: f32,
    },
    /// Suavidade fora de `0..=1`, ou `NaN`.
    #[error("light softness must be 0.0..=1.0, got {value}")]
    SoftnessOutOfRange {
        /// O valor recusado.
        value: f32,
    },
    /// Escuridão fora de `0..=1`, ou `NaN`.
    #[error("darkness must be 0.0..=1.0, got {value}")]
    DarknessOutOfRange {
        /// O valor recusado.
        value: f32,
    },
}

/// Gera um número da iluminação preso à sua faixa, com serde numérico que
/// recusa na leitura o que o construtor recusa.
macro_rules! lighting_value {
    ($(#[$meta:meta])* $name:ident, $range:expr, $refusal:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
        #[serde(try_from = "f32", into = "f32")]
        pub struct $name(f32);

        impl $name {
            /// Aceita a faixa do tipo, com os dois limites.
            ///
            /// # Errors
            ///
            /// [`LightingError`] fora da faixa ou para `NaN`.
            ///
            /// # Examples
            ///
            /// ```
            #[doc = concat!("use daidalos_core::document::", stringify!($name), ";")]
            ///
            #[doc = concat!("assert!(", stringify!($name), "::new(f32::NAN).is_err());")]
            /// ```
            pub fn new(value: f32) -> Result<Self, LightingError> {
                if !$range.contains(&value) {
                    return Err(LightingError::$refusal { value });
                }
                Ok(Self(value))
            }

            /// O número guardado.
            ///
            /// # Examples
            ///
            /// ```
            #[doc = concat!("use daidalos_core::document::", stringify!($name), ";")]
            ///
            #[doc = concat!("assert_eq!(", stringify!($name), "::new(0.5)?.get(), 0.5);")]
            /// # Ok::<(), daidalos_core::document::LightingError>(())
            /// ```
            #[must_use]
            pub const fn get(self) -> f32 {
                self.0
            }
        }

        impl TryFrom<f32> for $name {
            type Error = LightingError;

            fn try_from(value: f32) -> Result<Self, Self::Error> {
                Self::new(value)
            }
        }

        impl From<$name> for f32 {
            fn from(value: $name) -> Self {
                value.0
            }
        }
    };
}

lighting_value! {
    /// Alcance da luz em células, `0.5..=40`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::LightRadius;
    ///
    /// assert!(LightRadius::new(40.0).is_ok());
    /// assert!(LightRadius::new(0.4).is_err());
    /// ```
    LightRadius, (0.5..=40.0), RadiusOutOfRange
}

lighting_value! {
    /// Força da luz, `0.05..=1`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::LightIntensity;
    ///
    /// assert!(LightIntensity::new(0.05).is_ok());
    /// assert!(LightIntensity::new(0.0).is_err());
    /// ```
    LightIntensity, (0.05..=1.0), IntensityOutOfRange
}

lighting_value! {
    /// Fração do raio em que a luz vai caindo até zero, `0..=1`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::LightSoftness;
    ///
    /// assert!(LightSoftness::new(0.0).is_ok());
    /// assert!(LightSoftness::new(1.1).is_err());
    /// ```
    LightSoftness, (0.0..=1.0), SoftnessOutOfRange
}

lighting_value! {
    /// Quanto a cor do ambiente toma o lugar do branco, `0..=1`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::Darkness;
    ///
    /// assert!(Darkness::new(1.0).is_ok());
    /// assert!(Darkness::new(-0.1).is_err());
    /// ```
    Darkness, (0.0..=1.0), DarknessOutOfRange
}

impl LightIntensity {
    pub(super) const DEFAULT: Self = Self(0.9);
}

impl LightRadius {
    pub(super) const DEFAULT: Self = Self(4.0);
}

impl LightSoftness {
    pub(super) const DEFAULT: Self = Self(0.5);
}

impl Darkness {
    pub(super) const DEFAULT: Self = Self(0.7);
}
