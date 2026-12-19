use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{GroupId, LightSource, ObjectId, ObjectRef, Tint};
use crate::geometry::{OrientedBox, WorldPoint, WorldRect};

/// Um objeto colocado no mapa. `position` é o centro; `size` é o tamanho na
/// escala 1. Cada campo já é válido pelo próprio tipo. O espelhamento
/// (`flip_x`, `flip_y`) muda o desenho, não a caixa.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{
///     ObjectAssetId, ObjectId, ObjectRef, ObjectScale, ObjectSize, PlacedObject, Rotation,
/// };
/// use daidalos_core::geometry::WorldPoint;
/// use uuid::Uuid;
///
/// let table = PlacedObject {
///     id: ObjectId::from_uuid(Uuid::from_u128(1)),
///     asset: ObjectRef::Builtin { id: ObjectAssetId::new("mesa")? },
///     position: WorldPoint::new(4.0, 4.0)?,
///     size: ObjectSize::new(2.0, 1.0)?,
///     rotation: Rotation::new(90.0)?,
///     scale: ObjectScale::DEFAULT,
///     flip_x: false,
///     flip_y: false,
///     light: None,
///     blocks_light: false,
///     tint: None,
///     group: None,
/// };
/// assert!(table.contains(WorldPoint::new(4.0, 4.9)?));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacedObject {
    /// Id único no documento.
    pub id: ObjectId,
    /// A imagem desenhada.
    pub asset: ObjectRef,
    /// Centro, em células.
    pub position: WorldPoint,
    /// Largura e altura na escala 1.
    pub size: ObjectSize,
    /// Giro em torno do centro.
    pub rotation: Rotation,
    /// Multiplicador do tamanho.
    pub scale: ObjectScale,
    /// Espelhado no eixo horizontal do objeto.
    pub flip_x: bool,
    /// Espelhado no eixo vertical do objeto.
    pub flip_y: bool,
    /// A luz que o objeto emite, do centro dele; o raio não escala com o objeto.
    #[serde(default)]
    pub light: Option<LightSource>,
    /// Se a caixa girada do objeto faz sombra.
    #[serde(default)]
    pub blocks_light: bool,
    /// A cor multiplicada sobre a imagem; `None` é sem tinta.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tint: Option<Tint>,
    /// O grupo do objeto, se está em um.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<GroupId>,
}

/// Largura e altura de um objeto na escala 1, cada uma em `0.1..=40` células.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::ObjectSize;
///
/// let size = ObjectSize::new(2.0, 1.0)?;
/// assert_eq!((size.width(), size.height()), (2.0, 1.0));
/// assert!(ObjectSize::new(0.0, 1.0).is_err());
/// # Ok::<(), daidalos_core::document::ObjectError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawObjectSize", into = "RawObjectSize")]
pub struct ObjectSize {
    width: f32,
    height: f32,
}

/// O tamanho como gravado, antes de conferir a faixa.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawObjectSize {
    width: f32,
    height: f32,
}

/// Giro em graus, sempre em `0.0..360.0`; cresce de `+x` para `+y`.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::Rotation;
///
/// assert_eq!(Rotation::new(-15.0)?.degrees(), 345.0);
/// # Ok::<(), daidalos_core::document::ObjectError>(())
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "f32", into = "f32")]
pub struct Rotation(f32);

/// Multiplicador do tamanho de um objeto, em `0.1..=10`.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::ObjectScale;
///
/// assert_eq!(ObjectScale::DEFAULT.get(), 1.0);
/// assert!(ObjectScale::new(11.0).is_err());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "f32", into = "f32")]
pub struct ObjectScale(f32);

/// Valor de objeto recusado, citando o valor e a regra.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{ObjectError, ObjectScale};
///
/// assert_eq!(
///     ObjectScale::new(11.0),
///     Err(ObjectError::ScaleOutOfRange { value: 11.0 })
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Error)]
pub enum ObjectError {
    /// Id fora de 1..=40 caracteres de `a-z`, `0-9` e `-`.
    #[error("object asset id must be 1..=40 chars of a-z, 0-9 or '-', got {text:?}")]
    InvalidAssetId {
        /// O texto recusado, como chegou.
        text: String,
    },
    /// Largura ou altura fora de `0.1..=40` (ou `NaN`).
    #[error("object width and height must be 0.1..=40 cells, got {value}")]
    SizeOutOfRange {
        /// A medida recusada.
        value: f32,
    },
    /// Giro `NaN` ou infinito.
    #[error("object rotation must be a finite number of degrees, got {value}")]
    RotationNotFinite {
        /// O valor recusado.
        value: f32,
    },
    /// Escala fora de `0.1..=10` (ou `NaN`).
    #[error("object scale must be 0.1..=10, got {value}")]
    ScaleOutOfRange {
        /// O valor recusado.
        value: f32,
    },
}

impl PlacedObject {
    /// A caixa girada que o objeto ocupa, já com a escala.
    ///
    /// # Examples
    ///
    /// ```
    /// # use daidalos_core::document::*;
    /// # use daidalos_core::geometry::WorldPoint;
    /// # let object = PlacedObject {
    /// #     id: ObjectId::from_uuid(uuid::Uuid::nil()),
    /// #     asset: ObjectRef::Builtin { id: ObjectAssetId::new("bau")? },
    /// #     position: WorldPoint::new(0.0, 0.0)?,
    /// #     size: ObjectSize::new(2.0, 1.0)?,
    /// #     rotation: Rotation::default(),
    /// #     scale: ObjectScale::DEFAULT,
    /// #     flip_x: false,
    /// #     flip_y: false,
    /// #     light: None,
    /// #     blocks_light: false,
    /// #     tint: None,
    /// #     group: None,
    /// # };
    /// // objeto 2 × 1 sem giro, centrado na origem
    /// assert_eq!(object.oriented_box().corners()[0], WorldPoint::new(-1.0, -0.5)?);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn oriented_box(&self) -> OrientedBox {
        let half_scale = self.scale.get() / 2.0;
        OrientedBox::new(
            self.position,
            self.size.width() * half_scale,
            self.size.height() * half_scale,
            self.rotation.degrees(),
        )
    }

    /// A caixa alinhada aos eixos que envolve o objeto girado.
    ///
    /// # Examples
    ///
    /// ```
    /// # use daidalos_core::document::*;
    /// # use daidalos_core::geometry::WorldPoint;
    /// # let object = PlacedObject {
    /// #     id: ObjectId::from_uuid(uuid::Uuid::nil()),
    /// #     asset: ObjectRef::Builtin { id: ObjectAssetId::new("bau")? },
    /// #     position: WorldPoint::new(0.0, 0.0)?,
    /// #     size: ObjectSize::new(2.0, 1.0)?,
    /// #     rotation: Rotation::default(),
    /// #     scale: ObjectScale::DEFAULT,
    /// #     flip_x: false,
    /// #     flip_y: false,
    /// #     light: None,
    /// #     blocks_light: false,
    /// #     tint: None,
    /// #     group: None,
    /// # };
    /// assert_eq!(object.bounds().width(), 2.0);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn bounds(&self) -> WorldRect {
        self.oriented_box().bounds()
    }

    /// Se o ponto cai sobre o objeto (a caixa girada, não a transparência).
    ///
    /// # Examples
    ///
    /// ```
    /// # use daidalos_core::document::*;
    /// # use daidalos_core::geometry::WorldPoint;
    /// # let object = PlacedObject {
    /// #     id: ObjectId::from_uuid(uuid::Uuid::nil()),
    /// #     asset: ObjectRef::Builtin { id: ObjectAssetId::new("bau")? },
    /// #     position: WorldPoint::new(0.0, 0.0)?,
    /// #     size: ObjectSize::new(2.0, 1.0)?,
    /// #     rotation: Rotation::default(),
    /// #     scale: ObjectScale::DEFAULT,
    /// #     flip_x: false,
    /// #     flip_y: false,
    /// #     light: None,
    /// #     blocks_light: false,
    /// #     tint: None,
    /// #     group: None,
    /// # };
    /// assert!(object.contains(WorldPoint::new(0.9, 0.0)?));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn contains(&self, point: WorldPoint) -> bool {
        self.oriented_box().contains(point)
    }
}

impl ObjectSize {
    /// Aceita cada medida em `0.1..=40` células.
    ///
    /// # Errors
    ///
    /// [`ObjectError::SizeOutOfRange`] com a primeira medida fora da faixa.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::ObjectSize;
    ///
    /// assert!(ObjectSize::new(0.1, 40.0).is_ok());
    /// assert!(ObjectSize::new(1.0, 41.0).is_err());
    /// ```
    pub fn new(width: f32, height: f32) -> Result<Self, ObjectError> {
        let outside = |value: &f32| !(0.1..=40.0).contains(value);
        if let Some(value) = [width, height].into_iter().find(outside) {
            return Err(ObjectError::SizeOutOfRange { value });
        }
        Ok(Self { width, height })
    }

    /// Largura em células, na escala 1.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::ObjectSize;
    ///
    /// assert_eq!(ObjectSize::new(3.0, 2.0)?.width(), 3.0);
    /// # Ok::<(), daidalos_core::document::ObjectError>(())
    /// ```
    #[must_use]
    pub const fn width(self) -> f32 {
        self.width
    }

    /// Altura em células, na escala 1.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::ObjectSize;
    ///
    /// assert_eq!(ObjectSize::new(3.0, 2.0)?.height(), 2.0);
    /// # Ok::<(), daidalos_core::document::ObjectError>(())
    /// ```
    #[must_use]
    pub const fn height(self) -> f32 {
        self.height
    }
}

impl Rotation {
    /// Aceita qualquer ângulo finito e o traz para `0.0..360.0`.
    ///
    /// # Errors
    ///
    /// [`ObjectError::RotationNotFinite`] para `NaN` e infinito.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::Rotation;
    ///
    /// assert_eq!(Rotation::new(375.0)?.degrees(), 15.0);
    /// assert!(Rotation::new(f32::NAN).is_err());
    /// # Ok::<(), daidalos_core::document::ObjectError>(())
    /// ```
    pub fn new(degrees: f32) -> Result<Self, ObjectError> {
        if !degrees.is_finite() {
            return Err(ObjectError::RotationNotFinite { value: degrees });
        }
        let turned = degrees.rem_euclid(360.0);
        // um negativo minúsculo arredonda para 360 em `f32`
        Ok(Self(if turned < 360.0 { turned } else { 0.0 }))
    }

    /// O giro em graus, em `0.0..360.0`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::Rotation;
    ///
    /// assert_eq!(Rotation::default().degrees(), 0.0);
    /// ```
    #[must_use]
    pub const fn degrees(self) -> f32 {
        self.0
    }
}

impl ObjectScale {
    /// O tamanho original.
    pub const DEFAULT: Self = Self(1.0);

    /// Aceita `0.1..=10`.
    ///
    /// # Errors
    ///
    /// [`ObjectError::ScaleOutOfRange`] fora da faixa (e para `NaN`).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::ObjectScale;
    ///
    /// assert!(ObjectScale::new(10.0).is_ok());
    /// assert!(ObjectScale::new(0.05).is_err());
    /// ```
    pub fn new(value: f32) -> Result<Self, ObjectError> {
        if !(0.1..=10.0).contains(&value) {
            return Err(ObjectError::ScaleOutOfRange { value });
        }
        Ok(Self(value))
    }

    /// O multiplicador.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::ObjectScale;
    ///
    /// assert_eq!(ObjectScale::new(2.0)?.get(), 2.0);
    /// # Ok::<(), daidalos_core::document::ObjectError>(())
    /// ```
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }
}

impl Default for ObjectScale {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl TryFrom<RawObjectSize> for ObjectSize {
    type Error = ObjectError;

    fn try_from(raw: RawObjectSize) -> Result<Self, ObjectError> {
        Self::new(raw.width, raw.height)
    }
}

impl From<ObjectSize> for RawObjectSize {
    fn from(size: ObjectSize) -> Self {
        Self {
            width: size.width,
            height: size.height,
        }
    }
}

impl TryFrom<f32> for Rotation {
    type Error = ObjectError;

    fn try_from(degrees: f32) -> Result<Self, ObjectError> {
        Self::new(degrees)
    }
}

impl From<Rotation> for f32 {
    fn from(rotation: Rotation) -> Self {
        rotation.0
    }
}

impl TryFrom<f32> for ObjectScale {
    type Error = ObjectError;

    fn try_from(value: f32) -> Result<Self, ObjectError> {
        Self::new(value)
    }
}

impl From<ObjectScale> for f32 {
    fn from(scale: ObjectScale) -> Self {
        scale.0
    }
}

#[cfg(test)]
mod tests;
