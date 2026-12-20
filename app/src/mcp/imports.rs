//! Importação de textura, objeto e kit; tags e conjuntos.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use daidalos_core::library::TagName;
use daidalos_core::texture::{FittedImage, fit_texture_image};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use serde_json::{Value, json};

use super::catalog::{ObjectEntry, object_entries};
use super::failure::ToolFailure;
use super::reply;
use super::server::DaidalosServer;
use crate::editor::scatter_painting::ScatterBrush;
use crate::services::{
    KitImportPorts, KitSummary, LocalKitFolder, ScatterSet, ScatterSetName, SetBrush, SetObject,
    import_kit,
};

mod params;

use params::{Brush, ImportKit, ImportObject, ImportTexture, SaveScatterSet, SetObjectTags};

/// Sem janela não há diálogo: o caminho tem de ser completo, porque a pasta
/// atual do processo é a de quem o abriu.
fn absolute<'a>(field: &str, text: &'a str) -> Result<&'a Path, ToolFailure> {
    let path = Path::new(text);
    if path.is_absolute() {
        return Ok(path);
    }
    let reason = "expected an absolute path on this computer";
    Err(ToolFailure::invalid(field, &text, &reason))
}

/// Lê a imagem e, acima do limite, a reduz até caber.
fn fitted_file(text: &str) -> Result<FittedImage, ToolFailure> {
    let path = absolute("path", text)?;
    let bytes = std::fs::read(path).map_err(|error| {
        let reason = format!("expected a readable image file, failed: {error}");
        ToolFailure::invalid("path", &text, &reason)
    })?;
    fit_texture_image(&bytes).map_err(|error| ToolFailure::invalid("path", &text, &error))
}

fn summary_view(summary: &KitSummary) -> Value {
    let skipped: Vec<Value> = summary
        .skipped
        .iter()
        .map(|file| json!({ "path": file.path, "reason": file.reason.to_string() }))
        .collect();
    let mut view = json!({
        "name": summary.name,
        "objects": summary.objects,
        "textures": summary.textures,
        "reduced": summary.reduced,
        "skipped": skipped,
    });
    if let Some(problem) = &summary.manifest_problem {
        view["ignored_kit_json"] = json!(problem.to_string());
    }
    view
}

fn entry_named<'a>(
    entries: &'a [ObjectEntry],
    field: &str,
    id: &str,
) -> Result<&'a ObjectEntry, ToolFailure> {
    let found = entries.iter().find(|entry| entry.key() == id);
    found.ok_or_else(|| {
        let reason = "not found, expected the id or hash of an object from list_catalog";
        ToolFailure::invalid(field, &id, &reason)
    })
}

/// A barra pedida, presa nas faixas da barra do app.
fn brush_of(ask: Brush) -> SetBrush {
    let mut bar = ScatterBrush::default();
    bar = ask.radius.map_or(bar, |value| bar.with_radius(value));
    bar = ask.density.map_or(bar, |value| bar.with_density(value));
    bar = ask.scale_min.map_or(bar, |value| bar.with_scale_min(value));
    bar = ask.scale_max.map_or(bar, |value| bar.with_scale_max(value));
    bar = ask
        .random_rotation
        .map_or(bar, |value| bar.with_random_rotation(value));
    let (scale_min, scale_max) = bar.scales();
    SetBrush {
        radius: bar.radius(),
        density: bar.density(),
        scale_min,
        scale_max,
        random_rotation: bar.random_rotation(),
    }
}

impl DaidalosServer {
    /// Decodificar uma pasta inteira demora: roda fora das threads do protocolo.
    async fn kit_from(&self, folder: PathBuf) -> Result<KitSummary, ToolFailure> {
        let stores = self.ports.stores.clone();
        let task = tokio::task::spawn_blocking(move || {
            let folder = LocalKitFolder::at(folder);
            let ports = KitImportPorts {
                folder: &folder,
                objects: stores.objects.as_ref(),
                textures: stores.textures.as_ref(),
                kits: stores.kits.as_ref(),
            };
            import_kit(&ports, &AtomicBool::new(false), |_| {})
        });
        let imported = task.await.map_err(|error| {
            ToolFailure::new(format!("the kit import stopped before finishing: {error}"))
        })?;
        imported.map_err(|error| ToolFailure::new(error.to_string()))
    }

    fn set_objects(&self, ids: &[String]) -> Result<Vec<SetObject>, ToolFailure> {
        let entries = object_entries(&self.ports)?;
        ids.iter()
            .map(|id| {
                let entry = entry_named(&entries, "objects", id)?;
                Ok(SetObject {
                    asset: entry.asset.clone(),
                    size: entry.size,
                    light: entry.light,
                    blocks_light: entry.blocks_light,
                })
            })
            .collect()
    }

    fn require_unused(&self, name: &ScatterSetName) -> Result<(), ToolFailure> {
        let sets = self.ports.stores.scatter_sets.list();
        let sets = sets.map_err(|error| ToolFailure::new(error.to_string()))?;
        if sets.iter().all(|set| set.name().folded() != name.folded()) {
            return Ok(());
        }
        let reason = "already used, expected a new name or replace: true";
        Err(ToolFailure::invalid("name", &name.as_str(), &reason))
    }
}

#[tool_router(router = imports_router, vis = "pub(super)")]
impl DaidalosServer {
    #[tool(
        description = "Import a PNG, JPEG or WebP file as a floor texture and get its hash. \
                       Large images are reduced to fit."
    )]
    pub(super) async fn import_texture(
        &self,
        Parameters(ask): Parameters<ImportTexture>,
    ) -> Result<String, ToolFailure> {
        let fitted = fitted_file(&ask.path)?;
        let image = self.ports.stores.textures.import(&fitted.bytes);
        let image = image.map_err(|error| ToolFailure::invalid("path", &ask.path, &error))?;
        reply::json(&json!({
            "hash": image.hash,
            "width_px": image.width,
            "height_px": image.height,
            "reduced": fitted.reduced,
        }))
    }

    #[tool(
        description = "Import a top-view PNG, JPEG or WebP file as an object; its height follows \
                       the image proportion. Large images are reduced to fit."
    )]
    pub(super) async fn import_object(
        &self,
        Parameters(ask): Parameters<ImportObject>,
    ) -> Result<String, ToolFailure> {
        let fitted = fitted_file(&ask.path)?;
        let objects = &self.ports.stores.objects;
        let object = objects.import(&fitted.bytes, &ask.name, ask.width_cells);
        let object = object.map_err(|error| ToolFailure::invalid("path", &ask.path, &error))?;
        reply::json(&json!({
            "hash": object.hash,
            "name": object.name,
            "size": [object.size.width(), object.size.height()],
            "reduced": fitted.reduced,
        }))
    }

    #[tool(
        description = "Import a folder of images as an asset kit (objects, plus textures from its \
                       \"texturas\" subfolder). Replaces the kit of the same name."
    )]
    pub(super) async fn import_kit(
        &self,
        Parameters(ask): Parameters<ImportKit>,
    ) -> Result<String, ToolFailure> {
        let folder = absolute("folder", &ask.folder)?;
        if !folder.is_dir() {
            let reason = "expected an existing folder";
            return Err(ToolFailure::invalid("folder", &ask.folder, &reason));
        }
        let summary = self.kit_from(folder.to_owned()).await?;
        reply::json(&summary_view(&summary))
    }

    #[tool(description = "Replace the tags of an object; an empty list removes them all.")]
    pub(super) async fn set_object_tags(
        &self,
        Parameters(ask): Parameters<SetObjectTags>,
    ) -> Result<String, ToolFailure> {
        let entries = object_entries(&self.ports)?;
        let asset = entry_named(&entries, "object", &ask.object)?.asset.clone();
        let tags = ask.tags.iter().map(|text| {
            TagName::new(text).map_err(|error| ToolFailure::invalid("tags", text, &error))
        });
        let tags = tags.collect::<Result<Vec<_>, _>>()?;
        let store = &self.ports.stores.tags;
        store
            .set(&asset, tags)
            .map_err(|error| ToolFailure::new(error.to_string()))?;
        let all = store.all();
        let all = all.map_err(|error| ToolFailure::new(error.to_string()))?;
        reply::json(&json!({ "object": ask.object, "tags": all.effective(&asset, &[]) }))
    }

    #[tool(
        description = "Save a named set of objects with its scatter brush, to reuse with the \
                       scatter brush here and in the app."
    )]
    pub(super) async fn save_scatter_set(
        &self,
        Parameters(ask): Parameters<SaveScatterSet>,
    ) -> Result<String, ToolFailure> {
        let name = ScatterSetName::new(&ask.name)
            .map_err(|error| ToolFailure::invalid("name", &ask.name, &error))?;
        if !ask.replace {
            self.require_unused(&name)?;
        }
        let objects = self.set_objects(&ask.objects)?;
        let set = ScatterSet::new(name, objects, brush_of(ask.brush.unwrap_or_default()))
            .map_err(|error| ToolFailure::new(error.to_string()))?;
        let saved = json!(set);
        let store = &self.ports.stores.scatter_sets;
        store
            .save(set)
            .map_err(|error| ToolFailure::new(error.to_string()))?;
        reply::json(&saved)
    }
}

#[cfg(test)]
mod tests;
