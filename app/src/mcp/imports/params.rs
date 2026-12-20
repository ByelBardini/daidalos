//! Os parâmetros das ferramentas de importação, como o modelo os escreve.

use rmcp::schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(in crate::mcp) struct ImportTexture {
    /// Absolute path of the image file.
    pub(super) path: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(in crate::mcp) struct ImportObject {
    /// Absolute path of the image file.
    pub(super) path: String,
    /// Name shown in the objects panel.
    pub(super) name: String,
    /// Width in grid cells, 0.25 to 20.
    pub(super) width_cells: f32,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(in crate::mcp) struct ImportKit {
    /// Absolute path of the folder.
    pub(super) folder: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(in crate::mcp) struct SetObjectTags {
    /// Object id or hash from `list_catalog`.
    pub(super) object: String,
    /// The full list the object ends up with.
    pub(super) tags: Vec<String>,
}

/// Absent values keep the app defaults; values out of range are clamped.
#[derive(Debug, Clone, Copy, Default, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(in crate::mcp) struct Brush {
    /// Radius in cells.
    pub(super) radius: Option<f32>,
    /// Objects per stamp.
    pub(super) density: Option<u8>,
    /// Smallest scale, percent.
    pub(super) scale_min: Option<u16>,
    /// Largest scale, percent.
    pub(super) scale_max: Option<u16>,
    /// Whether each object turns at random.
    pub(super) random_rotation: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(in crate::mcp) struct SaveScatterSet {
    /// Set name, 1 to 80 characters.
    pub(super) name: String,
    /// 1 to 100 object ids or hashes from `list_catalog`.
    pub(super) objects: Vec<String>,
    pub(super) brush: Option<Brush>,
    /// Overwrite the set of the same name.
    #[serde(default)]
    pub(super) replace: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_set_is_not_replaced_by_default_and_unknown_fields_are_refused() {
        let ask: SaveScatterSet = serde_json::from_str(r#"{"name":"a","objects":[]}"#).unwrap();
        assert!(!ask.replace);
        assert!(serde_json::from_str::<ImportKit>(r#"{"folder":"a","x":1}"#).is_err());
    }
}
