//! A imagem do mapa para o modelo ver: o renderizador da exportação com réguas
//! em células, devolvida na resposta e gravada em `<dados>/daidalos/previews`.

use std::ops::RangeInclusive;
use std::path::PathBuf;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use daidalos_api::library::MapId;
use daidalos_core::document::{ExportArea, MapDocument};
use daidalos_core::export::{InspectionRequest, Preview, render_inspection};
use daidalos_core::geometry::CellCoord;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::schemars::JsonSchema;
use rmcp::{tool, tool_router};
use serde::Deserialize;
use serde_json::json;

use super::failure::ToolFailure;
use super::reply;
use super::server::DaidalosServer;
use crate::services::PackRenderAssets;

#[cfg(test)]
mod tests;

const DEFAULT_MAX_SIDE: u16 = 1600;
const MAX_SIDE: RangeInclusive<u16> = 400..=2400;
/// A faixa que as réguas somam em cima e à esquerda (`core/src/render/rulers.rs`).
const RULER_BAND: u32 = 32;

/// Um pedaço do mundo em células inteiras.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(super) struct Region {
    /// Left column.
    x: i32,
    /// Top row.
    y: i32,
    /// 1..=1000 cells.
    columns: u32,
    /// 1..=1000 cells.
    rows: u32,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(super) struct ViewMap {
    /// The map to look at.
    map_id: String,
    /// Part of the map; default: everything drawn.
    region: Option<Region>,
    /// Cell numbers on the top and left (default true).
    rulers: Option<bool>,
    /// Draw the grid (default true).
    grid: Option<bool>,
    /// Darkness and lights (default true).
    lighting: Option<bool>,
    /// Longest side of the drawing in pixels, 400..=2400 (default 1600).
    max_side: Option<u16>,
}

impl ViewMap {
    fn request(&self) -> Result<InspectionRequest, ToolFailure> {
        let max_side = self.max_side.unwrap_or(DEFAULT_MAX_SIDE);
        if !MAX_SIDE.contains(&max_side) {
            let expected = "expected 400..=2400 pixels";
            return Err(ToolFailure::invalid("max_side", &max_side, &expected));
        }
        Ok(InspectionRequest {
            region: self.region.as_ref().map(Region::area).transpose()?,
            rulers: self.rulers.unwrap_or(true),
            grid: self.grid.unwrap_or(true),
            lighting: self.lighting.unwrap_or(true),
            max_side,
        })
    }
}

impl Region {
    fn area(&self) -> Result<ExportArea, ToolFailure> {
        let origin = CellCoord::new(self.x, self.y);
        ExportArea::new(origin, self.columns, self.rows)
            .map_err(|error| ToolFailure::invalid("region", self, &error))
    }
}

/// Roda o desenho fora das threads do protocolo.
pub(super) async fn off_the_runtime<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, ToolFailure> + Send + 'static,
) -> Result<T, ToolFailure> {
    let done = tokio::task::spawn_blocking(work).await;
    done.map_err(|error| ToolFailure::new(format!("drawing the map stopped: {error}")))?
}

fn seen_text(seen: &Preview, rulers: bool, path: &std::path::Path) -> Result<String, ToolFailure> {
    let band = if rulers { RULER_BAND } else { 0 };
    let drawn = f64::from(seen.width.saturating_sub(band));
    let origin = seen.area.origin();
    reply::json(&json!({
        "path": path.display().to_string(),
        "region": {
            "x": origin.x(),
            "y": origin.y(),
            "columns": seen.area.columns(),
            "rows": seen.area.rows(),
        },
        "width": seen.width,
        "height": seen.height,
        "pixels_per_cell": drawn / f64::from(seen.area.columns()),
    }))
}

impl DaidalosServer {
    /// O documento de um mapa que existe e não está na lixeira.
    pub(super) async fn map_to_picture(&self, map_id: &str) -> Result<MapDocument, ToolFailure> {
        let found = self.ports.library.get_map(&MapId::new(map_id)).await;
        let found = found
            .map_err(|failure| ToolFailure::library(failure, &format!("map_id {map_id:?}")))?;
        Ok(found.document)
    }

    async fn inspect(
        &self,
        document: MapDocument,
        request: InspectionRequest,
    ) -> Result<Preview, ToolFailure> {
        let stores = self.ports.stores.clone();
        off_the_runtime(move || {
            let textures = stores.textures.as_ref();
            let objects = stores.objects.as_ref();
            let assets = PackRenderAssets::load(&document, textures, objects);
            render_inspection(&document, &request, &assets)
                .map_err(|error| ToolFailure::new(format!("map cannot be drawn: {error}")))
        })
        .await
    }

    /// Grava a última vista do mapa, para quem não vê a imagem da resposta.
    fn keep_preview(&self, map_id: &str, png: &[u8]) -> Result<PathBuf, ToolFailure> {
        let folder = self.ports.app_dir.join("previews");
        let path = folder.join(format!("{map_id}.png"));
        let refused = |error: &dyn std::fmt::Display| {
            let shown = path.display();
            ToolFailure::new(format!("preview file {shown} must be writable: {error}"))
        };
        std::fs::create_dir_all(&folder).map_err(|error| refused(&error))?;
        let sink = &self.ports.export_sink;
        let mut file = sink.open(&path).map_err(|error| refused(&error))?;
        file.write_all(png).map_err(|error| refused(&error))?;
        file.commit().map_err(|error| refused(&error))?;
        Ok(path)
    }
}

#[tool_router(router = view_router, vis = "pub(super)", allow_empty)]
impl DaidalosServer {
    #[tool(
        description = "Renders the map and returns the picture, also saved as a PNG file whose \
        path is in the reply. Rulers number the cells, so the number under a mark is its \
        coordinate. Shows the visible layers, never the game master notes."
    )]
    pub(super) async fn view_map(
        &self,
        Parameters(ask): Parameters<ViewMap>,
    ) -> Result<CallToolResult, ToolFailure> {
        let request = ask.request()?;
        let document = self.map_to_picture(&ask.map_id).await?;
        let seen = self.inspect(document, request).await?;
        let path = self.keep_preview(&ask.map_id, &seen.png)?;
        let text = seen_text(&seen, request.rulers, &path)?;
        Ok(CallToolResult::success(vec![
            ContentBlock::image(STANDARD.encode(&seen.png), "image/png"),
            ContentBlock::text(text),
        ]))
    }
}
