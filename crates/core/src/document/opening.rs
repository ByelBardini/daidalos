use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::ids::OpeningId;

/// Tipo da abertura: a porta bloqueia a luz, a janela deixa passar.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::OpeningKind;
///
/// assert_eq!(serde_json::to_string(&OpeningKind::Door)?, r#""door""#);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpeningKind {
    /// Porta.
    Door,
    /// Janela.
    Window,
}

/// Largura da abertura em células, garantida em `0.5..=4.0`.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::OpeningWidth;
///
/// assert_eq!(OpeningWidth::new(1.5)?.get(), 1.5);
/// assert!(OpeningWidth::new(4.5).is_err());
/// # Ok::<(), daidalos_core::document::OpeningWidthError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "f32", into = "f32")]
pub struct OpeningWidth(f32);

/// Largura da abertura fora da faixa, citando o valor.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{OpeningWidth, OpeningWidthError};
///
/// assert_eq!(OpeningWidth::new(0.4), Err(OpeningWidthError::OutOfRange { value: 0.4 }));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Error)]
pub enum OpeningWidthError {
    /// Fora de `0.5..=4.0` célula, ou `NaN`.
    #[error("opening width must be 0.5..=4.0 cells, got {value}")]
    OutOfRange {
        /// O valor recusado.
        value: f32,
    },
}

impl OpeningWidth {
    /// A largura de uma abertura colocada com um clique: 1 célula.
    pub const DEFAULT: Self = Self(1.0);

    /// Aceita `0.5..=4.0` célula.
    ///
    /// # Errors
    ///
    /// [`OpeningWidthError::OutOfRange`] para `< 0.5`, `> 4` ou `NaN`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::OpeningWidth;
    ///
    /// assert!(OpeningWidth::new(0.5).is_ok());
    /// assert!(OpeningWidth::new(0.4).is_err());
    /// ```
    pub fn new(value: f32) -> Result<Self, OpeningWidthError> {
        if value.is_nan() || !(0.5..=4.0).contains(&value) {
            return Err(OpeningWidthError::OutOfRange { value });
        }
        Ok(Self(value))
    }

    /// A largura em células.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::OpeningWidth;
    ///
    /// assert_eq!(OpeningWidth::DEFAULT.get(), 1.0);
    /// ```
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }
}

impl TryFrom<f32> for OpeningWidth {
    type Error = OpeningWidthError;

    fn try_from(value: f32) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<OpeningWidth> for f32 {
    fn from(width: OpeningWidth) -> Self {
        width.get()
    }
}

/// Posição ao longo de um segmento, de 0 (início) a 1 (fim).
///
/// # Examples
///
/// ```
/// use daidalos_core::document::SegmentFraction;
///
/// assert_eq!(SegmentFraction::new(0.5)?.get(), 0.5);
/// assert!(SegmentFraction::new(1.2).is_err());
/// # Ok::<(), daidalos_core::document::SegmentFractionError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "f32", into = "f32")]
pub struct SegmentFraction(f32);

/// Fração do segmento fora de `0..=1`, citando o valor.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{SegmentFraction, SegmentFractionError};
///
/// assert_eq!(
///     SegmentFraction::new(-0.1),
///     Err(SegmentFractionError::OutOfRange { value: -0.1 })
/// );
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Error)]
pub enum SegmentFractionError {
    /// Fora de `0.0..=1.0`, ou `NaN`.
    #[error("segment fraction must be 0.0..=1.0, got {value}")]
    OutOfRange {
        /// O valor recusado.
        value: f32,
    },
}

impl SegmentFraction {
    /// O meio do segmento.
    pub const MIDDLE: Self = Self(0.5);

    /// Aceita `0.0..=1.0`.
    ///
    /// # Errors
    ///
    /// [`SegmentFractionError::OutOfRange`] para fora da faixa ou `NaN`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::SegmentFraction;
    ///
    /// assert!(SegmentFraction::new(1.0).is_ok());
    /// assert!(SegmentFraction::new(f32::NAN).is_err());
    /// ```
    pub fn new(value: f32) -> Result<Self, SegmentFractionError> {
        if value.is_nan() || !(0.0..=1.0).contains(&value) {
            return Err(SegmentFractionError::OutOfRange { value });
        }
        Ok(Self(value))
    }

    /// A fração do comprimento do segmento.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::SegmentFraction;
    ///
    /// assert_eq!(SegmentFraction::MIDDLE.get(), 0.5);
    /// ```
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }
}

impl TryFrom<f32> for SegmentFraction {
    type Error = SegmentFractionError;

    fn try_from(value: f32) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<SegmentFraction> for f32 {
    fn from(fraction: SegmentFraction) -> Self {
        fraction.get()
    }
}

/// Uma porta ou janela presa a um segmento de uma parede. Campos públicos
/// porque cada um já é válido pelo próprio tipo; quem confere se cabe no
/// segmento é a [`Wall`](super::Wall) que a guarda.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{Opening, OpeningId, OpeningKind, OpeningWidth, SegmentFraction};
/// use uuid::Uuid;
///
/// let door = Opening {
///     id: OpeningId::from_uuid(Uuid::from_u128(1)),
///     kind: OpeningKind::Door,
///     segment: 0,
///     center: SegmentFraction::MIDDLE,
///     width: OpeningWidth::DEFAULT,
/// };
/// assert_eq!(door.segment, 0);
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Opening {
    /// Id, único dentro da parede.
    pub id: OpeningId,
    /// Porta ou janela.
    pub kind: OpeningKind,
    /// Índice do segmento da parede onde ela está.
    pub segment: usize,
    /// Centro, como fração do comprimento do segmento.
    pub center: SegmentFraction,
    /// Largura, em células.
    pub width: OpeningWidth,
}
