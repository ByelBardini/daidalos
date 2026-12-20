//! Os parâmetros das ferramentas de objetos, como o modelo os escreve.

use rmcp::schemars::JsonSchema;
use serde::Deserialize;

use crate::mcp::lights::LightChoice;

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(in crate::mcp) struct PlaceObjects {
    /// The map to edit.
    pub(super) map_id: String,
    /// An objects layer. Default: the first one of the map.
    pub(super) layer_id: Option<String>,
    pub(super) objects: Vec<NewObject>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(super) struct NewObject {
    /// Object id or hash from `list_catalog`.
    pub(super) asset: String,
    /// Center, in cells.
    pub(super) x: f32,
    pub(super) y: f32,
    /// Degrees, clockwise.
    pub(super) rotation: Option<f32>,
    /// 0.1 to 10.
    pub(super) scale: Option<f32>,
    #[serde(default)]
    pub(super) flip_x: bool,
    #[serde(default)]
    pub(super) flip_y: bool,
    pub(super) tint: Option<NewTint>,
    pub(super) light: Option<LightChoice>,
    /// Whether it casts shadow.
    pub(super) blocks_light: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(super) struct NewTint {
    /// "#rrggbb".
    pub(super) color: String,
    /// 0.01 to 1.0. Default 0.6.
    pub(super) strength: Option<f32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(in crate::mcp) struct EditObjects {
    /// The map to edit.
    pub(super) map_id: String,
    /// Applied in order.
    pub(super) operations: Vec<ObjectOperation>,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "lowercase")]
pub(super) enum Axis {
    /// Left to right.
    Horizontal,
    /// Top to bottom.
    Vertical,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum ObjectOperation {
    /// Either dx/dy (offset) or, for a single object, x/y (new center).
    Move {
        object_ids: Vec<String>,
        dx: Option<f32>,
        dy: Option<f32>,
        x: Option<f32>,
        y: Option<f32>,
    },
    /// Either degrees (each object's new rotation) or by (turn the whole
    /// selection around its center).
    Rotate {
        object_ids: Vec<String>,
        degrees: Option<f32>,
        by: Option<f32>,
    },
    /// Either scale (each object's new scale, 0.1 to 10) or factor (resize the
    /// whole selection around its center).
    Scale {
        object_ids: Vec<String>,
        scale: Option<f32>,
        factor: Option<f32>,
    },
    /// Toggles the flip.
    Mirror {
        object_ids: Vec<String>,
        axis: Axis,
    },
    /// color and/or strength (0.01 to 1.0), or clear: true.
    Tint {
        object_ids: Vec<String>,
        color: Option<String>,
        strength: Option<f32>,
        #[serde(default)]
        clear: bool,
    },
    SetLight {
        object_ids: Vec<String>,
        light: LightChoice,
    },
    SetBlocksLight {
        object_ids: Vec<String>,
        blocks_light: bool,
    },
    Group {
        object_ids: Vec<String>,
    },
    Ungroup {
        object_ids: Vec<String>,
    },
    ToFront {
        object_ids: Vec<String>,
    },
    ToBack {
        object_ids: Vec<String>,
    },
    /// Copies offset by dx/dy (default 0.5).
    Duplicate {
        object_ids: Vec<String>,
        dx: Option<f32>,
        dy: Option<f32>,
    },
    Remove {
        object_ids: Vec<String>,
    },
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(in crate::mcp) struct ScatterObjects {
    /// The map to edit.
    pub(super) map_id: String,
    /// An objects layer. Default: the first one of the map.
    pub(super) layer_id: Option<String>,
    /// The stroke, as [x, y] points in cells.
    pub(super) path: Vec<[f32; 2]>,
    /// Object ids or hashes. Exclusive with set.
    pub(super) objects: Option<Vec<String>>,
    /// Name of a saved scatter set. Exclusive with objects.
    pub(super) set: Option<String>,
    /// 0.5 to 10 cells. Brush values default to the set's (or the editor's)
    /// and are clamped to the range.
    pub(super) radius: Option<f32>,
    /// Objects per stamp, 1 to 10.
    pub(super) density: Option<u8>,
    /// Percent, 10 to 300.
    pub(super) scale_min: Option<u16>,
    /// Percent, 10 to 300.
    pub(super) scale_max: Option<u16>,
    pub(super) random_rotation: Option<bool>,
    /// Same seed, same result. Default: a new one, returned in the answer.
    pub(super) seed: Option<u64>,
}
