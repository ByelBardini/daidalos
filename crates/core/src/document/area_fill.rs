use serde::{Deserialize, Serialize};

mod erasure;
mod mirror;
mod stroke;

use super::brush::BrushPath;
use super::color::Color;
use super::floor_geometry::FloorGeometry;
use super::ids::{GroupId, ShapeId};
use super::paint::Paint;
use crate::geometry::WorldRect;

pub use stroke::{ShapeStroke, StrokeWidth, StrokeWidthError};

/// Um item da camada de Chão (o "Preenchimento" da spec): o que cobre (forma,
/// traço de pincel ou células), a pintura do miolo e o contorno opcionais, cada
/// um cor ou textura, e os recortes da borracha. Para mudar, constrói-se outro
/// com o mesmo id.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{AreaFill, Color, Paint, ShapeId};
/// use daidalos_core::geometry::{ShapeGeometry, WorldPoint, WorldRect};
/// use uuid::Uuid;
///
/// let rect = WorldRect::from_corners(WorldPoint::new(1.0, 1.0)?, WorldPoint::new(9.0, 7.0)?);
/// let fill = AreaFill::new(
///     ShapeId::from_uuid(Uuid::from_u128(1)),
///     ShapeGeometry::rect(rect)?,
///     Some(Paint::Solid(Color::rgb(0x8a, 0x82, 0x73))),
///     None,
/// );
/// assert_eq!(fill.bounds(), rect);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "AreaFillRepr")]
pub struct AreaFill {
    id: ShapeId,
    geometry: FloorGeometry,
    fill: Option<Paint>,
    stroke: Option<ShapeStroke>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    erasures: Vec<BrushPath>,
    #[serde(skip_serializing_if = "Option::is_none")]
    group: Option<GroupId>,
}

/// Item lido: aceita a pintura do schema 4 e a cor solta do schema 3
/// (`"fill":"#rrggbb"`, `"stroke":{"color":…}`), que vira `Paint::Solid`. A
/// escrita é sempre a do schema atual.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AreaFillRepr {
    id: ShapeId,
    geometry: FloorGeometry,
    fill: Option<FillInput>,
    stroke: Option<StrokeInput>,
    #[serde(default)]
    erasures: Vec<BrushPath>,
    #[serde(default)]
    group: Option<GroupId>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum FillInput {
    Paint(Paint),
    SchemaThree(Color),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum StrokeInput {
    Paint(ShapeStroke),
    SchemaThree(SchemaThreeStroke),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SchemaThreeStroke {
    color: Color,
    width: StrokeWidth,
}

impl From<AreaFillRepr> for AreaFill {
    fn from(repr: AreaFillRepr) -> Self {
        Self {
            id: repr.id,
            geometry: repr.geometry,
            fill: repr.fill.map(|input| match input {
                FillInput::Paint(paint) => paint,
                FillInput::SchemaThree(color) => Paint::Solid(color),
            }),
            erasures: repr.erasures,
            group: repr.group,
            stroke: repr.stroke.map(|input| match input {
                StrokeInput::Paint(stroke) => stroke,
                StrokeInput::SchemaThree(old) => ShapeStroke {
                    paint: Paint::Solid(old.color),
                    width: old.width,
                },
            }),
        }
    }
}

impl AreaFill {
    /// Junta as partes já validadas, sem recorte. Traço e células levam a
    /// tinta em `fill` e não têm contorno.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{AreaFill, CellSet, Color, FloorGeometry, Paint, ShapeId};
    /// use daidalos_core::geometry::CellCoord;
    /// use uuid::Uuid;
    ///
    /// let tile = FloorGeometry::Cells(CellSet::new(vec![CellCoord::new(0, 0)])?);
    /// let paint = Some(Paint::Solid(Color::rgb(0, 0, 0)));
    /// let fill = AreaFill::new(ShapeId::from_uuid(Uuid::nil()), tile, paint, None);
    /// assert!(fill.erasures().is_empty());
    /// # Ok::<(), daidalos_core::document::CellSetError>(())
    /// ```
    #[must_use]
    pub fn new(
        id: ShapeId,
        geometry: impl Into<FloorGeometry>,
        fill: Option<Paint>,
        stroke: Option<ShapeStroke>,
    ) -> Self {
        Self {
            id,
            geometry: geometry.into(),
            fill,
            stroke,
            erasures: Vec::new(),
            group: None,
        }
    }

    /// O id da forma.
    ///
    /// # Examples
    ///
    /// ```
    /// # use daidalos_core::document::{AreaFill, Color, Paint, ShapeId};
    /// # use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
    /// # use uuid::Uuid;
    /// # let circle = ShapeGeometry::ellipse(WorldPoint::new(0.0, 0.0)?, 1.0, 1.0)?;
    /// let id = ShapeId::from_uuid(Uuid::from_u128(5));
    /// let fill = AreaFill::new(id, circle, Some(Paint::Solid(Color::rgb(0, 0, 0))), None);
    /// assert_eq!(fill.id(), id);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn id(&self) -> ShapeId {
        self.id
    }

    /// O grupo do item, se está em um.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{AreaFill, ShapeId};
    /// use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
    /// use uuid::Uuid;
    ///
    /// let circle = ShapeGeometry::ellipse(WorldPoint::new(0.0, 0.0)?, 1.0, 1.0)?;
    /// let fill = AreaFill::new(ShapeId::from_uuid(Uuid::nil()), circle, None, None);
    /// assert_eq!(fill.group(), None);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn group(&self) -> Option<GroupId> {
        self.group
    }

    /// O mesmo item dentro do grupo, ou fora de qualquer um (`None`). Toda
    /// outra edição mantém o grupo.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{AreaFill, ShapeId};
    /// use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
    /// use uuid::Uuid;
    ///
    /// let circle = ShapeGeometry::ellipse(WorldPoint::new(0.0, 0.0)?, 1.0, 1.0)?;
    /// let fill = AreaFill::new(ShapeId::from_uuid(Uuid::nil()), circle, None, None);
    /// use daidalos_core::document::GroupId;
    ///
    /// let group = Some(GroupId::from_uuid(Uuid::from_u128(1)));
    /// assert_eq!(fill.with_group(group).group(), group);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn with_group(&self, group: Option<GroupId>) -> Self {
        Self {
            group,
            ..self.clone()
        }
    }

    /// O que o item cobre, antes dos recortes.
    ///
    /// # Examples
    ///
    /// ```
    /// # use daidalos_core::document::{AreaFill, Color, Paint, ShapeId};
    /// # use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
    /// # use uuid::Uuid;
    /// let circle = ShapeGeometry::ellipse(WorldPoint::new(0.0, 0.0)?, 1.0, 1.0)?;
    /// let fill = AreaFill::new(ShapeId::from_uuid(Uuid::nil()), circle.clone(), Some(Paint::Solid(Color::rgb(0, 0, 0))), None);
    /// assert_eq!(fill.geometry().shape(), Some(&circle));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn geometry(&self) -> &FloorGeometry {
        &self.geometry
    }

    /// A pintura do preenchimento, se ligado (`None`: a forma é só contorno, ou
    /// invisível sem ele).
    ///
    /// # Examples
    ///
    /// ```
    /// # use daidalos_core::document::{AreaFill, Color, Paint, ShapeId};
    /// # use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
    /// # use uuid::Uuid;
    /// # let circle = ShapeGeometry::ellipse(WorldPoint::new(0.0, 0.0)?, 1.0, 1.0)?;
    /// let water = Paint::Solid(Color::rgb(0x4f, 0x6f, 0x7a));
    /// let fill = AreaFill::new(ShapeId::from_uuid(Uuid::nil()), circle, Some(water.clone()), None);
    /// assert_eq!(fill.fill(), Some(&water));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn fill(&self) -> Option<&Paint> {
        self.fill.as_ref()
    }

    /// O contorno, se ligado.
    ///
    /// # Examples
    ///
    /// ```
    /// # use daidalos_core::document::{AreaFill, Color, Paint, ShapeId, ShapeStroke, StrokeWidth};
    /// # use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
    /// # use uuid::Uuid;
    /// # let circle = ShapeGeometry::ellipse(WorldPoint::new(0.0, 0.0)?, 1.0, 1.0)?;
    /// let stroke = ShapeStroke { paint: Paint::Solid(Color::rgb(0, 0, 0)), width: StrokeWidth::DEFAULT };
    /// let fill = AreaFill::new(ShapeId::from_uuid(Uuid::nil()), circle, Some(Paint::Solid(Color::rgb(9, 9, 9))), Some(stroke.clone()));
    /// assert_eq!(fill.stroke(), Some(&stroke));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn stroke(&self) -> Option<&ShapeStroke> {
        self.stroke.as_ref()
    }

    /// A caixa da geometria, sem a espessura do contorno e sem descontar os
    /// recortes; a do traço inclui meia largura.
    ///
    /// # Examples
    ///
    /// ```
    /// # use daidalos_core::document::{AreaFill, Color, Paint, ShapeId};
    /// # use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
    /// # use uuid::Uuid;
    /// let circle = ShapeGeometry::ellipse(WorldPoint::new(2.0, 2.0)?, 1.0, 1.0)?;
    /// let fill = AreaFill::new(ShapeId::from_uuid(Uuid::nil()), circle, Some(Paint::Solid(Color::rgb(0, 0, 0))), None);
    /// assert_eq!(fill.bounds().min(), WorldPoint::new(1.0, 1.0)?);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn bounds(&self) -> WorldRect {
        self.geometry.bounds()
    }

    /// O mesmo item com outra pintura e outro contorno; os recortes ficam.
    ///
    /// # Examples
    ///
    /// ```
    /// # use daidalos_core::document::{AreaFill, Color, Paint, ShapeId};
    /// # use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
    /// # use uuid::Uuid;
    /// # let circle = ShapeGeometry::ellipse(WorldPoint::new(0.0, 0.0)?, 1.0, 1.0)?;
    /// let fill = AreaFill::new(ShapeId::from_uuid(Uuid::nil()), circle, None, None);
    /// let water = Paint::Solid(Color::rgb(0x4f, 0x6f, 0x7a));
    /// assert_eq!(fill.with_style(Some(water.clone()), None).fill(), Some(&water));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn with_style(&self, fill: Option<Paint>, stroke: Option<ShapeStroke>) -> Self {
        Self {
            fill,
            stroke,
            ..self.clone()
        }
    }

    /// O mesmo item cobrindo outra área; os recortes ficam onde estão (para
    /// levá-los junto, [`AreaFill::moved_to`]).
    ///
    /// # Examples
    ///
    /// ```
    /// # use daidalos_core::document::{AreaFill, ShapeId};
    /// # use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
    /// # use uuid::Uuid;
    /// let small = ShapeGeometry::ellipse(WorldPoint::new(0.0, 0.0)?, 1.0, 1.0)?;
    /// let large = ShapeGeometry::ellipse(WorldPoint::new(0.0, 0.0)?, 4.0, 4.0)?;
    /// let fill = AreaFill::new(ShapeId::from_uuid(Uuid::nil()), small, None, None);
    /// assert_eq!(fill.with_geometry(large.clone()).geometry().shape(), Some(&large));
    /// # Ok::<(), daidalos_core::geometry::ShapeError>(())
    /// ```
    #[must_use]
    pub fn with_geometry(&self, geometry: impl Into<FloorGeometry>) -> Self {
        Self {
            geometry: geometry.into(),
            ..self.clone()
        }
    }
}

#[cfg(test)]
mod tests;
