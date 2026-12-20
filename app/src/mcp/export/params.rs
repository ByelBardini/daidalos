//! Os parâmetros de `export_map`, como o modelo os escreve.

use rmcp::schemars::JsonSchema;
use serde::Deserialize;

/// O arquivo pedido.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "snake_case")]
pub(in crate::mcp) enum FileFormat {
    Png,
    Jpg,
    Webp,
    WebpLossless,
    /// Lorkarium file.
    Lkmap,
}

/// O pedaço do mundo que vira arquivo.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "lowercase")]
pub(in crate::mcp) enum AreaName {
    Content,
    Marked,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(in crate::mcp) struct ExportMap {
    /// The map to export.
    pub(super) map_id: String,
    /// File format.
    pub(super) format: FileFormat,
    /// 10..=400 (default 70).
    pub(super) pixels_per_cell: Option<u16>,
    /// jpg and webp only, 1..=100 (default 90).
    pub(super) quality: Option<u8>,
    /// Draw the grid (default: as the map shows it).
    pub(super) grid: Option<bool>,
    /// Darkness and lights (default true).
    pub(super) lighting: Option<bool>,
    /// Layer ids to draw (default: the visible ones). Notes layers: use master.
    pub(super) layers: Option<Vec<String>>,
    /// Default: the marked export area if the map has one, else the content.
    pub(super) area: Option<AreaName>,
    /// Game master image: numbered notes and their legend (not for lkmap).
    #[serde(default)]
    pub(super) master: bool,
}
