use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::color::Color;
use super::ids::ShapeId;
use super::paint::Paint;
use crate::geometry::{ShapeGeometry, WorldRect};

/// Espessura do contorno em células, garantida em `(0.0, 1.0]`.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::StrokeWidth;
///
/// assert_eq!(StrokeWidth::new(0.25)?.get(), 0.25);
/// assert!(StrokeWidth::new(0.0).is_err());
/// # Ok::<(), daidalos_core::document::StrokeWidthError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "f32", into = "f32")]
pub struct StrokeWidth(f32);

/// Espessura do contorno fora da faixa, citando o valor.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{StrokeWidth, StrokeWidthError};
///
/// assert_eq!(StrokeWidth::new(1.5), Err(StrokeWidthError::OutOfRange { value: 1.5 }));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Error)]
pub enum StrokeWidthError {
    /// Fora de `(0.0, 1.0]` célula, ou `NaN`.
    #[error("stroke width must be (0.0, 1.0] cells, got {value}")]
    OutOfRange {
        /// O valor recusado.
        value: f32,
    },
}

impl StrokeWidth {
    /// A espessura de um contorno recém-ligado: 0,1 célula.
    pub const DEFAULT: Self = Self(0.1);

    /// Aceita `(0.0, 1.0]` célula.
    ///
    /// # Errors
    ///
    /// [`StrokeWidthError::OutOfRange`] para `<= 0`, `> 1` ou `NaN`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::StrokeWidth;
    ///
    /// assert!(StrokeWidth::new(1.0).is_ok());
    /// assert!(StrokeWidth::new(1.01).is_err());
    /// ```
    pub fn new(value: f32) -> Result<Self, StrokeWidthError> {
        if value.is_nan() || value <= 0.0 || value > 1.0 {
            return Err(StrokeWidthError::OutOfRange { value });
        }
        Ok(Self(value))
    }

    /// A espessura em células.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::StrokeWidth;
    ///
    /// assert_eq!(StrokeWidth::DEFAULT.get(), 0.1);
    /// ```
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }
}

impl Default for StrokeWidth {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl TryFrom<f32> for StrokeWidth {
    type Error = StrokeWidthError;

    fn try_from(value: f32) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<StrokeWidth> for f32 {
    fn from(width: StrokeWidth) -> Self {
        width.get()
    }
}

/// Contorno de uma forma. Campos públicos porque cada um já é válido pelo
/// próprio tipo.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{Color, Paint, ShapeStroke, StrokeWidth};
///
/// let paint = Paint::Solid(Color::rgb(0x5b, 0x56, 0x4d));
/// let stroke = ShapeStroke { paint, width: StrokeWidth::DEFAULT };
/// assert_eq!(stroke.width.get(), 0.1);
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShapeStroke {
    /// A pintura da linha: cor ou textura.
    pub paint: Paint,
    /// A espessura, em células.
    pub width: StrokeWidth,
}

/// Uma forma pintada (o "Preenchimento" da spec): geometria, pintura do
/// miolo e contorno opcionais, cada um cor ou textura. Para mudar, constrói-se outra com o
/// mesmo id.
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
    geometry: ShapeGeometry,
    fill: Option<Paint>,
    stroke: Option<ShapeStroke>,
}

/// Forma lida: aceita a pintura do schema 4 e a cor solta do schema 3
/// (`"fill":"#rrggbb"`, `"stroke":{"color":…}`), que vira `Paint::Solid`. A
/// escrita é sempre a do schema atual.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AreaFillRepr {
    id: ShapeId,
    geometry: ShapeGeometry,
    fill: Option<FillInput>,
    stroke: Option<StrokeInput>,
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
    /// Junta as partes já validadas.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{AreaFill, Color, Paint, ShapeId};
    /// use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
    /// use uuid::Uuid;
    ///
    /// let circle = ShapeGeometry::ellipse(WorldPoint::new(0.0, 0.0)?, 1.0, 1.0)?;
    /// let fill = AreaFill::new(ShapeId::from_uuid(Uuid::nil()), circle, Some(Paint::Solid(Color::rgb(0, 0, 0))), None);
    /// assert!(fill.stroke().is_none());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn new(
        id: ShapeId,
        geometry: ShapeGeometry,
        fill: Option<Paint>,
        stroke: Option<ShapeStroke>,
    ) -> Self {
        Self {
            id,
            geometry,
            fill,
            stroke,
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

    /// A geometria (ler por [`ShapeGeometry::view`]).
    ///
    /// # Examples
    ///
    /// ```
    /// # use daidalos_core::document::{AreaFill, Color, Paint, ShapeId};
    /// # use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
    /// # use uuid::Uuid;
    /// let circle = ShapeGeometry::ellipse(WorldPoint::new(0.0, 0.0)?, 1.0, 1.0)?;
    /// let fill = AreaFill::new(ShapeId::from_uuid(Uuid::nil()), circle.clone(), Some(Paint::Solid(Color::rgb(0, 0, 0))), None);
    /// assert_eq!(fill.geometry(), &circle);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn geometry(&self) -> &ShapeGeometry {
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

    /// A caixa da geometria (sem a espessura do contorno).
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
    pub const fn bounds(&self) -> WorldRect {
        self.geometry.bounds()
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    #[test]
    fn zero_width_refuses_citing_it() {
        let refused = StrokeWidth::new(0.0).unwrap_err();
        assert_eq!(refused, StrokeWidthError::OutOfRange { value: 0.0 });
        assert_eq!(
            refused.to_string(),
            "stroke width must be (0.0, 1.0] cells, got 0"
        );
    }

    #[test]
    fn width_above_one_cell_refuses_citing_it() {
        let refused = StrokeWidth::new(1.01).unwrap_err();
        assert!(refused.to_string().ends_with("got 1.01"), "{refused}");
    }

    #[test]
    fn nan_width_is_refused() {
        assert!(StrokeWidth::new(f32::NAN).is_err());
    }

    #[test]
    fn one_cell_is_the_widest_accepted() {
        assert_eq!(StrokeWidth::new(1.0).unwrap().get(), 1.0);
    }

    #[test]
    fn default_width_is_a_tenth_of_a_cell() {
        assert_eq!(StrokeWidth::default(), StrokeWidth::new(0.1).unwrap());
    }

    const HEAD: &str = r#"{"id":"00000000-0000-0000-0000-000000000001","geometry":{"kind":"rect","min":[1.0,1.0],"max":[9.0,7.0]},"#;
    const TEXTURE: &str = r##"{"kind":"texture","texture":{"kind":"builtin","id":"pedra-lisa"},"scale":2.0,"fallback":"#8a8273"}"##;

    fn solid(red: u8, green: u8, blue: u8) -> Paint {
        Paint::Solid(Color::rgb(red, green, blue))
    }

    fn read(tail: &str) -> AreaFill {
        serde_json::from_str(&format!("{HEAD}{tail}")).unwrap()
    }

    #[test]
    fn stroke_width_out_of_range_in_json_is_refused() {
        let json = r##"{"paint":{"kind":"color","color":"#000000"},"width":0}"##;
        let refused = serde_json::from_str::<ShapeStroke>(json).unwrap_err();
        assert!(refused.to_string().contains("got 0"), "{refused}");
    }

    #[test]
    fn area_fill_round_trips_through_json() {
        let tail = r##""fill":{"kind":"color","color":"#8a8273"},"stroke":{"paint":{"kind":"color","color":"#5b564d"},"width":0.1}}"##;
        let shape = read(tail);
        assert_eq!(shape.id(), ShapeId::from_uuid(Uuid::from_u128(1)));
        assert_eq!(shape.fill(), Some(&solid(0x8a, 0x82, 0x73)));
        assert_eq!(
            serde_json::to_string(&shape).unwrap(),
            format!("{HEAD}{tail}")
        );
    }

    #[test]
    fn texture_fill_and_texture_stroke_coexist() {
        let tail = format!(r#""fill":{TEXTURE},"stroke":{{"paint":{TEXTURE},"width":0.1}}}}"#);
        let shape = read(&tail);
        assert!(shape.fill().is_some_and(Paint::is_texture));
        assert!(
            shape
                .stroke()
                .is_some_and(|stroke| stroke.paint.is_texture())
        );
        assert_eq!(
            serde_json::to_string(&shape).unwrap(),
            format!("{HEAD}{tail}")
        );
    }

    #[test]
    fn shape_with_neither_fill_nor_stroke_is_valid() {
        let tail = r#""fill":null,"stroke":null}"#;
        let shape = read(tail);
        assert!(shape.fill().is_none() && shape.stroke().is_none());
        assert_eq!(
            serde_json::to_string(&shape).unwrap(),
            format!("{HEAD}{tail}")
        );
    }

    #[test]
    fn outline_only_shape_writes_fill_as_null() {
        let tail =
            r##""fill":null,"stroke":{"paint":{"kind":"color","color":"#a0503a"},"width":0.1}}"##;
        let shape = read(tail);
        assert_eq!(shape.fill(), None);
        assert_eq!(
            serde_json::to_string(&shape).unwrap(),
            format!("{HEAD}{tail}")
        );
    }

    #[test]
    fn schema_3_shape_reads_as_solid_paints_and_writes_schema_4() {
        let shape = read(r##""fill":"#8a8273","stroke":{"color":"#5b564d","width":0.1}}"##);
        assert_eq!(shape.fill(), Some(&solid(0x8a, 0x82, 0x73)));
        let stroke = shape.stroke().unwrap();
        assert_eq!(stroke.paint, solid(0x5b, 0x56, 0x4d));
        assert_eq!(stroke.width, StrokeWidth::DEFAULT);
        let written = serde_json::to_string(&shape).unwrap();
        assert!(
            written.contains(r##""fill":{"kind":"color","color":"#8a8273"}"##),
            "{written}"
        );
    }

    #[test]
    fn schema_3_shape_without_paint_reads_without_paint() {
        let shape = read(r#""fill":null,"stroke":null}"#);
        assert!(shape.fill().is_none() && shape.stroke().is_none());
    }

    #[test]
    fn area_fill_with_unknown_field_is_refused() {
        let json = r#"{"id":"00000000-0000-0000-0000-000000000001","geometry":{"kind":"ellipse","center":[0,0],"radii":[1,1]},"fill":null,"stroke":null,"texture":"pedra"}"#;
        let refused = serde_json::from_str::<AreaFill>(json).unwrap_err();
        assert!(refused.to_string().contains("texture"), "{refused}");
    }

    #[test]
    fn fill_that_is_not_a_paint_nor_a_color_is_refused() {
        let json = format!(r#"{HEAD}"fill":"pedra","stroke":null}}"#);
        assert!(serde_json::from_str::<AreaFill>(&json).is_err());
    }
}
