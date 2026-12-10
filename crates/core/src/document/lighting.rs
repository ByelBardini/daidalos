//! Os valores de iluminação gravados no documento: luz, ambiente, ponto e área.

mod values;

use serde::{Deserialize, Serialize};

use super::color::Color;
use super::ids::{AreaId, LightId};
use crate::geometry::{ShapeGeometry, WorldPoint};

pub use values::{Darkness, LightIntensity, LightRadius, LightSoftness, LightingError};

/// A luz que um ponto ou um objeto emite. A força é cheia até
/// `radius × (1 − softness)` e cai linear até zero em `radius`.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::LightSource;
///
/// assert_eq!(LightSource::DEFAULT.radius.get(), 4.0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LightSource {
    /// Cor da luz.
    pub color: Color,
    /// Força no centro.
    pub intensity: LightIntensity,
    /// Alcance, em células.
    pub radius: LightRadius,
    /// Fração do raio em que a força cai.
    pub softness: LightSoftness,
}

/// A luz de fundo de um lugar. O multiplicador sobre o mapa é
/// `branco × (1 − darkness) + color × darkness`.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::Ambient;
///
/// assert_eq!(Ambient::default().color.to_hex(), "#1b2440");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ambient {
    /// Cor para onde o ambiente puxa.
    pub color: Color,
    /// Quanto puxa.
    pub darkness: Darkness,
}

/// A iluminação do mapa inteiro. O padrão é desligada, com o ambiente de noite.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::LightingSettings;
///
/// assert!(!LightingSettings::default().enabled);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LightingSettings {
    /// Se o mapa é desenhado com luz e sombra.
    pub enabled: bool,
    /// O ambiente fora das áreas.
    pub ambient: Ambient,
}

/// Um ponto de luz de uma camada de Iluminação.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{LightId, LightSource, PointLight};
/// use daidalos_core::geometry::WorldPoint;
/// use uuid::Uuid;
///
/// let light = PointLight {
///     id: LightId::from_uuid(Uuid::from_u128(1)),
///     position: WorldPoint::new(2.0, 3.0)?,
///     source: LightSource::DEFAULT,
/// };
/// assert_eq!(light.position.x(), 2.0);
/// # Ok::<(), daidalos_core::geometry::WorldError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PointLight {
    /// Id, único no documento.
    pub id: LightId,
    /// Onde a luz está.
    pub position: WorldPoint,
    /// O que ela emite.
    pub source: LightSource,
}

/// O que uma área faz com a luz dentro dela.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::AreaEffect;
///
/// assert_eq!(
///     serde_json::to_string(&AreaEffect::MagicDarkness)?,
///     r#"{"kind":"magic_darkness"}"#
/// );
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(from = "AreaEffectRepr", into = "AreaEffectRepr")]
pub enum AreaEffect {
    /// Troca o ambiente ali.
    Ambient(Ambient),
    /// Nada ilumina ali.
    MagicDarkness,
    /// A área inteira é uma fonte: a luz sai do contorno até o raio, e as
    /// paredes fazem sombra.
    Light(LightSource),
}

/// Forma gravada: variante sem campos nomeados ignoraria o
/// `deny_unknown_fields`, então `magic_darkness` é uma struct vazia aqui.
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum AreaEffectRepr {
    Ambient {
        color: Color,
        darkness: Darkness,
    },
    MagicDarkness {},
    Light {
        color: Color,
        intensity: LightIntensity,
        // Áreas gravadas antes de a luz delas ter alcance.
        #[serde(default = "default_reach")]
        radius: LightRadius,
        softness: LightSoftness,
    },
}

const fn default_reach() -> LightRadius {
    LightRadius::DEFAULT
}

/// Uma área clara, escura ou acesa de uma camada de Iluminação.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{AreaEffect, AreaId, LightArea};
/// use daidalos_core::geometry::{ShapeGeometry, WorldPoint, WorldRect};
/// use uuid::Uuid;
///
/// let corners = (WorldPoint::new(0.0, 0.0)?, WorldPoint::new(4.0, 3.0)?);
/// let area = LightArea {
///     id: AreaId::from_uuid(Uuid::from_u128(1)),
///     geometry: ShapeGeometry::rect(WorldRect::from_corners(corners.0, corners.1))?,
///     effect: AreaEffect::MagicDarkness,
/// };
/// assert_eq!(area.effect, AreaEffect::MagicDarkness);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LightArea {
    /// Id, único no documento.
    pub id: AreaId,
    /// O contorno da área.
    pub geometry: ShapeGeometry,
    /// O efeito dentro dela.
    pub effect: AreaEffect,
}

impl LightSource {
    /// A luz que a ferramenta Luz põe: `#ffd9a0`, 0,9, raio 4, suavidade 0,5.
    pub const DEFAULT: Self = Self {
        color: Color::rgb(0xff, 0xd9, 0xa0),
        intensity: LightIntensity::DEFAULT,
        radius: LightRadius::DEFAULT,
        softness: LightSoftness::DEFAULT,
    };
}

impl Default for Ambient {
    /// Noite: `#1b2440` com escuridão 0,7.
    fn default() -> Self {
        Self {
            color: Color::rgb(0x1b, 0x24, 0x40),
            darkness: Darkness::DEFAULT,
        }
    }
}

impl From<AreaEffect> for AreaEffectRepr {
    fn from(effect: AreaEffect) -> Self {
        match effect {
            AreaEffect::Ambient(Ambient { color, darkness }) => Self::Ambient { color, darkness },
            AreaEffect::MagicDarkness => Self::MagicDarkness {},
            AreaEffect::Light(LightSource {
                color,
                intensity,
                radius,
                softness,
            }) => Self::Light {
                color,
                intensity,
                radius,
                softness,
            },
        }
    }
}

impl From<AreaEffectRepr> for AreaEffect {
    fn from(repr: AreaEffectRepr) -> Self {
        match repr {
            AreaEffectRepr::Ambient { color, darkness } => {
                Self::Ambient(Ambient { color, darkness })
            }
            AreaEffectRepr::MagicDarkness {} => Self::MagicDarkness,
            AreaEffectRepr::Light {
                color,
                intensity,
                radius,
                softness,
            } => Self::Light(LightSource {
                color,
                intensity,
                radius,
                softness,
            }),
        }
    }
}

#[cfg(test)]
mod tests;
