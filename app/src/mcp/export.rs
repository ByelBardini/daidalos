//! Exportação do mapa em arquivo, com as escolhas e os limites do diálogo do
//! app, em `<Imagens>/Daidalos` e sem sobrescrever o que já existe.

use std::path::Path;
use std::sync::Arc;

use daidalos_core::document::MapDocument;
use daidalos_core::export::{
    ExportProgress, ExportReport, Flow, export_image, export_lorkarium, export_master_image,
};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use serde_json::json;

use super::failure::ToolFailure;
use super::server::DaidalosServer;
use super::{AssetStores, reply};
use crate::editor::export_options::is_master_image;
use crate::services::{ExportSink, PackRenderAssets};

mod destination;
mod params;
mod plan;
#[cfg(test)]
mod tests;

use params::ExportMap;
use plan::Plan;

/// Sem faixa de andamento nem cancelamento: a chamada espera o arquivo.
struct Unwatched;

impl ExportProgress for Unwatched {
    fn report(&mut self, _: u8) -> Flow {
        Flow::Continue
    }
}

/// O que o desenho leva para fora das threads do protocolo.
struct Job {
    document: MapDocument,
    plan: Plan,
    stores: AssetStores,
    sink: Arc<dyn ExportSink>,
}

impl Job {
    fn write(&self, path: &Path) -> Result<ExportReport, ToolFailure> {
        let refused = |error: &dyn std::fmt::Display| {
            ToolFailure::new(format!("export file {}: {error}", path.display()))
        };
        let textures = self.stores.textures.as_ref();
        let objects = self.stores.objects.as_ref();
        let assets = PackRenderAssets::load(&self.document, textures, objects);
        let (map, options) = (&self.document, &self.plan.options);
        let mut file = self.sink.open(path).map_err(|error| refused(&error))?;
        let report = if self.plan.lorkarium {
            export_lorkarium(map, options, &assets, &mut Unwatched, &mut file)
                .map_err(|error| refused(&error))?
        } else if is_master_image(map, options) {
            export_master_image(map, options, &assets, &mut Unwatched, &mut file)
                .map_err(|error| refused(&error))?
        } else {
            export_image(map, options, &assets, &mut Unwatched, &mut file)
                .map_err(|error| refused(&error))?
        };
        file.commit().map_err(|error| refused(&error))?;
        Ok(report)
    }

    /// Reserva um nome livre em `folder` e grava nele.
    fn run(self, folder: &Path) -> Result<String, ToolFailure> {
        let reserved = destination::reserve(folder, &self.plan.stem, self.plan.extension).map_err(
            |error| {
                let shown = folder.display();
                ToolFailure::new(format!("export folder {shown} must be writable: {error}"))
            },
        )?;
        let report = self.write(reserved.path())?;
        reply::json(&json!({
            "path": reserved.keep().display().to_string(),
            "width": self.plan.size.width,
            "height": self.plan.size.height,
            "missing_objects": report.missing_objects,
        }))
    }
}

#[tool_router(router = export_router, vis = "pub(super)", allow_empty)]
impl DaidalosServer {
    #[tool(
        description = "Writes the map to a new file in the user's Pictures\\Daidalos folder, \
        never over an existing one. Formats: png, jpg, webp, webp_lossless, lkmap (Lorkarium, at \
        most 100 x 100 cells). Returns the path, the size in pixels and how many objects had no \
        picture."
    )]
    pub(super) async fn export_map(
        &self,
        Parameters(ask): Parameters<ExportMap>,
    ) -> Result<String, ToolFailure> {
        let document = self.map_to_picture(&ask.map_id).await?;
        let plan = Plan::of(&document, &ask)?;
        let folder = self.ports.export_dir.clone().ok_or_else(|| {
            let expected = "expected a system pictures folder, got none on this computer";
            ToolFailure::new(format!("cannot export: {expected}"))
        })?;
        let job = Job {
            document,
            plan,
            stores: self.ports.stores.clone(),
            sink: self.ports.export_sink.clone(),
        };
        super::view::off_the_runtime(move || job.run(&folder)).await
    }
}
