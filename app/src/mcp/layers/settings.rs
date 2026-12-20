//! `edit_map_settings`: a aparência do grid e a área de exportação.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    Color, ExportArea, GridLineStyle, GridSettings, GridThickness, MapDocument, Opacity,
};
use daidalos_core::geometry::CellCoord;
use rmcp::schemars::JsonSchema;
use serde::Deserialize;

use crate::mcp::failure::ToolFailure;

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(in crate::mcp) struct EditMapSettings {
    /// The map to edit.
    pub(super) map_id: String,
    /// Grid fields to change.
    grid: Option<GridChange>,
    /// Marks the export area.
    export_area: Option<AreaCells>,
    /// Removes the export area (export then covers the content).
    #[serde(default)]
    clear_export_area: bool,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "lowercase")]
enum LineStyle {
    Line,
    Dotted,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
struct GridChange {
    /// "#rrggbb".
    color: Option<String>,
    /// 0.0 to 1.0.
    opacity: Option<f32>,
    /// Line width in cells, above 0 up to 0.5.
    thickness: Option<f32>,
    style: Option<LineStyle>,
    visible: Option<bool>,
}

/// A área em células inteiras.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
struct AreaCells {
    /// Left column.
    x: i32,
    /// Top row.
    y: i32,
    /// 1 to 1000.
    columns: u32,
    /// 1 to 1000.
    rows: u32,
}

pub(super) fn commands(
    document: &MapDocument,
    ask: &EditMapSettings,
) -> Result<Vec<EditCommand>, ToolFailure> {
    let mut commands = Vec::new();
    if let Some(change) = &ask.grid {
        let settings = changed_grid(document.grid(), change)?;
        commands.push(EditCommand::SetGrid { settings });
    }
    match (ask.export_area, ask.clear_export_area) {
        (Some(area), true) => {
            return Err(ToolFailure::invalid(
                "clear_export_area",
                &area,
                &"expected either export_area or clear_export_area, not both",
            ));
        }
        (Some(area), false) => commands.push(EditCommand::SetExportArea {
            area: Some(export_area(area)?),
        }),
        (None, true) => commands.push(EditCommand::SetExportArea { area: None }),
        (None, false) => {}
    }
    if commands.is_empty() {
        return Err(ToolFailure::new(
            "nothing to change, expected grid, export_area or clear_export_area",
        ));
    }
    Ok(commands)
}

fn export_area(area: AreaCells) -> Result<ExportArea, ToolFailure> {
    let origin = CellCoord::new(area.x, area.y);
    ExportArea::new(origin, area.columns, area.rows)
        .map_err(|error| ToolFailure::new(error.to_string()))
}

fn changed_grid(grid: GridSettings, change: &GridChange) -> Result<GridSettings, ToolFailure> {
    let color = match &change.color {
        None => grid.color,
        Some(text) => Color::from_hex(text)
            .map_err(|error| ToolFailure::invalid("grid color", text, &error))?,
    };
    let opacity = change.opacity.map_or(Ok(grid.opacity), Opacity::new);
    let thickness = change
        .thickness
        .map_or(Ok(grid.thickness), GridThickness::new);
    let style = change.style.map_or(grid.style, |style| match style {
        LineStyle::Line => GridLineStyle::Line,
        LineStyle::Dotted => GridLineStyle::Dotted,
    });
    Ok(GridSettings {
        color,
        opacity: opacity.map_err(|error| ToolFailure::new(error.to_string()))?,
        thickness: thickness.map_err(|error| ToolFailure::new(error.to_string()))?,
        style,
        visible: change.visible.unwrap_or(grid.visible),
    })
}
