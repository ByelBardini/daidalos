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

/// Desenho de porta ou janela, um dos que vêm embutidos no app.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::OpeningSprite;
///
/// assert_eq!(serde_json::to_string(&OpeningSprite::DoorWood)?, r#""door_wood""#);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpeningSprite {
    /// Porta de madeira.
    DoorWood,
    /// Porta reforçada.
    DoorReinforced,
    /// Porta dupla.
    DoorDouble,
    /// Porta de grade.
    DoorGrate,
    /// Janela de vidro.
    WindowGlass,
    /// Janela com grades.
    WindowBars,
    /// Janela de venezianas.
    WindowShutter,
}

impl OpeningSprite {
    /// O tipo de abertura que este desenho veste.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{OpeningKind, OpeningSprite};
    ///
    /// assert_eq!(OpeningSprite::WindowBars.kind(), OpeningKind::Window);
    /// ```
    #[must_use]
    pub const fn kind(self) -> OpeningKind {
        match self {
            Self::DoorWood | Self::DoorReinforced | Self::DoorDouble | Self::DoorGrate => {
                OpeningKind::Door
            }
            Self::WindowGlass | Self::WindowBars | Self::WindowShutter => OpeningKind::Window,
        }
    }

    /// O desenho de quem não escolheu: porta de madeira ou janela de vidro.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{OpeningKind, OpeningSprite};
    ///
    /// assert_eq!(OpeningSprite::default_for(OpeningKind::Door), OpeningSprite::DoorWood);
    /// ```
    #[must_use]
    pub const fn default_for(kind: OpeningKind) -> Self {
        match kind {
            OpeningKind::Door => Self::DoorWood,
            OpeningKind::Window => Self::WindowGlass,
        }
    }
}

/// Uma porta ou janela presa a um segmento de uma parede. Campos públicos
/// porque cada um já é válido pelo próprio tipo; quem confere se cabe no
/// segmento, e se o desenho e `open` combinam com o tipo, é a
/// [`Wall`](super::Wall) que a guarda.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{
///     Opening, OpeningId, OpeningKind, OpeningSprite, OpeningWidth, SegmentFraction,
/// };
/// use uuid::Uuid;
///
/// let door = Opening {
///     id: OpeningId::from_uuid(Uuid::from_u128(1)),
///     kind: OpeningKind::Door,
///     segment: 0,
///     center: SegmentFraction::MIDDLE,
///     width: OpeningWidth::DEFAULT,
///     sprite: OpeningSprite::DoorWood,
///     open: false,
///     flip_x: false,
///     flip_y: false,
/// };
/// assert_eq!(door.segment, 0);
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "RawOpening")]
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
    /// O desenho; do mesmo tipo que `kind`.
    pub sprite: OpeningSprite,
    /// Porta aberta; janela nunca abre.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub open: bool,
    /// Espelhada ao longo do segmento: troca o lado da dobradiça.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub flip_x: bool,
    /// Espelhada através da parede: troca o lado de abrir.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub flip_y: bool,
}

impl Opening {
    /// A mesma abertura como `kind`: ganha o desenho padrão do novo tipo e
    /// fecha; os espelhos ficam. Já sendo desse tipo, nada muda.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{
    ///     Opening, OpeningId, OpeningKind, OpeningSprite, OpeningWidth, SegmentFraction,
    /// };
    /// use uuid::Uuid;
    ///
    /// let door = Opening {
    ///     id: OpeningId::from_uuid(Uuid::from_u128(1)),
    ///     kind: OpeningKind::Door,
    ///     segment: 0,
    ///     center: SegmentFraction::MIDDLE,
    ///     width: OpeningWidth::DEFAULT,
    ///     sprite: OpeningSprite::DoorGrate,
    ///     open: true,
    ///     flip_x: false,
    ///     flip_y: false,
    /// };
    /// let window = door.with_kind(OpeningKind::Window);
    /// assert_eq!((window.sprite, window.open), (OpeningSprite::WindowGlass, false));
    /// ```
    #[must_use]
    pub fn with_kind(&self, kind: OpeningKind) -> Self {
        if self.kind == kind {
            return self.clone();
        }
        Self {
            kind,
            sprite: OpeningSprite::default_for(kind),
            open: false,
            ..self.clone()
        }
    }
}

/// A abertura como gravada: até o schema 11 não há desenho, porta aberta nem
/// espelho.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawOpening {
    id: OpeningId,
    kind: OpeningKind,
    segment: usize,
    center: SegmentFraction,
    width: OpeningWidth,
    #[serde(default)]
    sprite: Option<OpeningSprite>,
    #[serde(default)]
    open: bool,
    #[serde(default)]
    flip_x: bool,
    #[serde(default)]
    flip_y: bool,
}

impl From<RawOpening> for Opening {
    fn from(raw: RawOpening) -> Self {
        Self {
            id: raw.id,
            kind: raw.kind,
            segment: raw.segment,
            center: raw.center,
            width: raw.width,
            sprite: (raw.sprite).unwrap_or_else(|| OpeningSprite::default_for(raw.kind)),
            open: raw.open,
            flip_x: raw.flip_x,
            flip_y: raw.flip_y,
        }
    }
}

#[cfg(test)]
mod tests;
