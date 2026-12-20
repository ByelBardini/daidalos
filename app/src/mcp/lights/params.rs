//! Os parâmetros de `edit_lights` e os valores de luz que os objetos também usam.

use daidalos_core::document::{Color, LightIntensity, LightRadius, LightSoftness, LightSource};
use rmcp::schemars::JsonSchema;
use serde::Deserialize;

use crate::mcp::failure::ToolFailure;

/// A recusa de um valor do core, que já cita o valor e o esperado.
pub(super) fn refused(error: impl std::fmt::Display) -> ToolFailure {
    ToolFailure::new(error.to_string())
}

pub(super) fn hex(field: &str, text: &str) -> Result<Color, ToolFailure> {
    Color::from_hex(text).map_err(|error| ToolFailure::invalid(field, &text, &error))
}

/// A luz de um objeto; o valor ausente fica como estava.
#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(in crate::mcp) struct LightChoice {
    /// false removes the object's light. Default true.
    enabled: Option<bool>,
    /// "#rrggbb".
    color: Option<String>,
    /// 0.05 to 1.0.
    intensity: Option<f32>,
    /// 0.5 to 40 cells.
    radius: Option<f32>,
    /// 0.0 (hard edge) to 1.0.
    softness: Option<f32>,
}

impl LightChoice {
    /// A luz com que o objeto fica: a de antes (ou a padrão do editor) com os
    /// campos dados.
    pub(in crate::mcp) fn resolve(
        &self,
        current: Option<LightSource>,
    ) -> Result<Option<LightSource>, ToolFailure> {
        if self.enabled == Some(false) {
            return Ok(None);
        }
        let values = SourceValues {
            color: self.color.as_deref(),
            intensity: self.intensity,
            radius: self.radius,
            softness: self.softness,
        };
        let source = current.unwrap_or(LightSource::DEFAULT);
        values.applied(source).map(Some)
    }
}

/// Os campos de uma fonte de luz como o modelo os escreveu.
#[derive(Debug, Clone, Copy)]
pub(super) struct SourceValues<'a> {
    pub(super) color: Option<&'a str>,
    pub(super) intensity: Option<f32>,
    pub(super) radius: Option<f32>,
    pub(super) softness: Option<f32>,
}

impl SourceValues<'_> {
    pub(super) fn applied(self, mut source: LightSource) -> Result<LightSource, ToolFailure> {
        if let Some(text) = self.color {
            source.color = hex("color", text)?;
        }
        if let Some(value) = self.intensity {
            source.intensity = LightIntensity::new(value).map_err(refused)?;
        }
        if let Some(value) = self.radius {
            source.radius = LightRadius::new(value).map_err(refused)?;
        }
        if let Some(value) = self.softness {
            source.softness = LightSoftness::new(value).map_err(refused)?;
        }
        Ok(source)
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(in crate::mcp) struct EditLights {
    /// The map to edit.
    pub(super) map_id: String,
    /// Turns the map's lighting on or off.
    pub(super) enabled: Option<bool>,
    /// The light wherever no area or lamp reaches.
    pub(super) ambient: Option<AmbientChange>,
    /// Applied in order.
    #[serde(default)]
    pub(super) operations: Vec<LightOperation>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(super) struct AmbientChange {
    /// "#rrggbb".
    pub(super) color: Option<String>,
    /// 0.0 (daylight) to 1.0 (pitch black).
    pub(super) darkness: Option<f32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum AreaShapeAsk {
    Rect {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    },
    /// Center and radii.
    Ellipse { x: f32, y: f32, rx: f32, ry: f32 },
    /// At least 3 [x, y] points.
    Polygon { points: Vec<[f32; 2]> },
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "snake_case")]
pub(super) enum EffectAsk {
    Ambient,
    MagicDarkness,
    Light,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum LightOperation {
    /// A point light. Unset values are the editor's defaults (warm, radius 4).
    AddLight {
        /// A lighting layer. Default: the first one of the map.
        layer_id: Option<String>,
        x: f32,
        y: f32,
        color: Option<String>,
        intensity: Option<f32>,
        radius: Option<f32>,
        softness: Option<f32>,
    },
    ChangeLight {
        light_id: String,
        color: Option<String>,
        intensity: Option<f32>,
        radius: Option<f32>,
        softness: Option<f32>,
    },
    MoveLight {
        light_id: String,
        x: f32,
        y: f32,
    },
    RemoveLight {
        light_id: String,
    },
    /// color and darkness apply to "ambient"; color, intensity, radius and
    /// softness to "light"; `magic_darkness` takes none.
    AddArea {
        /// A lighting layer. Default: the first one of the map.
        layer_id: Option<String>,
        shape: AreaShapeAsk,
        effect: EffectAsk,
        color: Option<String>,
        darkness: Option<f32>,
        intensity: Option<f32>,
        radius: Option<f32>,
        softness: Option<f32>,
    },
    ChangeArea {
        area_id: String,
        shape: Option<AreaShapeAsk>,
        effect: Option<EffectAsk>,
        color: Option<String>,
        darkness: Option<f32>,
        intensity: Option<f32>,
        radius: Option<f32>,
        softness: Option<f32>,
    },
    MoveArea {
        area_id: String,
        dx: f32,
        dy: f32,
    },
    RemoveArea {
        area_id: String,
    },
}
