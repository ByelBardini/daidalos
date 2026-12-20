//! Das escolhas do modelo ao que o core recebe, pelo mesmo modelo do diálogo de
//! exportar (`ExportForm`): camadas, área, grid, limites e nome do arquivo.

use daidalos_core::document::{Layer, LayerId, MapDocument};
use daidalos_core::export::{
    AreaChoice, ExportError, ExportOptions, ImageSize, Quality, SizeVerdict,
};
use daidalos_core::geometry::PixelsPerCell;

use super::params::{AreaName, ExportMap, FileFormat};
use crate::editor::export_options::{
    ExportForm, ExportMemory, FormatChoice, is_master_image, offers_in_export,
};
use crate::i18n::{MessageArg, Translator};
use crate::mcp::failure::ToolFailure;
use crate::services::suggested_file_stem;

/// Um pedido já conferido: cabe no formato e tem o que desenhar.
pub(super) struct Plan {
    pub(super) options: ExportOptions,
    pub(super) lorkarium: bool,
    pub(super) size: ImageSize,
    pub(super) stem: String,
    pub(super) extension: &'static str,
}

impl Plan {
    pub(super) fn of(map: &MapDocument, ask: &ExportMap) -> Result<Self, ToolFailure> {
        let form = filled_form(map, ask)?;
        let lorkarium = matches!(ask.format, FileFormat::Lkmap);
        let size = if lorkarium {
            let summary = form.lorkarium_summary(map);
            summary.map_err(|error| refused(ask, &error))?.size
        } else {
            image_size(&form, map, ask)?
        };
        let options = form.options(map);
        let options =
            options.ok_or_else(|| refused(ask, &"the map cannot be exported like this"))?;
        Ok(Self {
            stem: file_stem(map, &options)?,
            extension: extension_of(ask.format),
            options,
            lorkarium,
            size,
        })
    }
}

fn refused(ask: &ExportMap, reason: &dyn std::fmt::Display) -> ToolFailure {
    ToolFailure::new(format!("map_id {:?}: {reason}", ask.map_id))
}

fn image_size(
    form: &ExportForm,
    map: &MapDocument,
    ask: &ExportMap,
) -> Result<ImageSize, ToolFailure> {
    let summary = form.summary(map).map_err(|error| refused(ask, &error))?;
    let ImageSize { width, height } = summary.size;
    match summary.verdict {
        SizeVerdict::OverFormat { max_side } => {
            let error = ExportError::OverFormat {
                width,
                height,
                max_side,
            };
            Err(refused(ask, &error))
        }
        SizeVerdict::Fits | SizeVerdict::Large => Ok(summary.size),
    }
}

fn memory_of(ask: &ExportMap) -> Result<ExportMemory, ToolFailure> {
    let standard = ExportMemory::default();
    let quality = ask.quality.map(|value| {
        Quality::new(value).map_err(|error| ToolFailure::invalid("quality", &value, &error))
    });
    let pixels = ask.pixels_per_cell.map(|value| {
        PixelsPerCell::new(f32::from(value))
            .map_err(|error| ToolFailure::invalid("pixels_per_cell", &value, &error))
    });
    let format = match ask.format {
        FileFormat::Png => FormatChoice::Png,
        FileFormat::Jpg => FormatChoice::Jpeg,
        FileFormat::Webp | FileFormat::WebpLossless => FormatChoice::Webp,
        FileFormat::Lkmap => FormatChoice::Lorkarium,
    };
    Ok(ExportMemory {
        format,
        quality: quality.transpose()?.unwrap_or(standard.quality),
        lossless: matches!(ask.format, FileFormat::WebpLossless),
        pixels_per_cell: pixels.transpose()?.unwrap_or(standard.pixels_per_cell),
        lighting: ask.lighting.unwrap_or(standard.lighting),
    })
}

fn filled_form(map: &MapDocument, ask: &ExportMap) -> Result<ExportForm, ToolFailure> {
    let mut form = ExportForm::new(map, memory_of(ask)?);
    if let Some(grid) = ask.grid {
        form.set_grid(grid);
    }
    if ask.master && matches!(ask.format, FileFormat::Lkmap) {
        let expected = "lkmap is the players' map, expected master false or an image format";
        return Err(ToolFailure::invalid("master", &ask.master, &expected));
    }
    form.set_master(ask.master);
    if let Some(area) = ask.area {
        form.set_area(area_of(map, area)?);
    }
    if let Some(layers) = &ask.layers {
        choose_layers(&mut form, map, layers)?;
    }
    Ok(form)
}

fn area_of(map: &MapDocument, area: AreaName) -> Result<AreaChoice, ToolFailure> {
    match area {
        AreaName::Content => Ok(AreaChoice::Content),
        AreaName::Marked if map.export_area().is_some() => Ok(AreaChoice::Marked),
        AreaName::Marked => {
            let expected = "the map has no marked export area, expected area \"content\" or an \
                area marked first";
            Err(ToolFailure::invalid("area", &"marked", &expected))
        }
    }
}

fn choose_layers(
    form: &mut ExportForm,
    map: &MapDocument,
    wanted: &[String],
) -> Result<(), ToolFailure> {
    for layer in map.layers() {
        form.set_layer(layer.id(), false);
    }
    for text in wanted {
        form.set_layer(layer_named(map, text)?, true);
    }
    Ok(())
}

fn layer_named(map: &MapDocument, text: &str) -> Result<LayerId, ToolFailure> {
    let found = map
        .layers()
        .iter()
        .find(|layer| layer.id().to_string() == text);
    let unknown = "expected a layer id from get_map";
    let layer: &Layer = found.ok_or_else(|| ToolFailure::invalid("layers", &text, &unknown))?;
    if !offers_in_export(layer) {
        let expected = "a notes layer is only drawn with master true";
        return Err(ToolFailure::invalid("layers", &text, &expected));
    }
    Ok(layer.id())
}

/// O nome do mapa; a imagem do mestre diz no nome o que é, como no app.
fn file_stem(map: &MapDocument, options: &ExportOptions) -> Result<String, ToolFailure> {
    let name = map.name().as_str();
    if !is_master_image(map, options) {
        return Ok(suggested_file_stem(name));
    }
    let translator = Translator::pt_br()
        .map_err(|error| ToolFailure::new(format!("file name could not be built: {error}")))?;
    let args = [("map", MessageArg::from(name))];
    let named = translator.tr_with("export-master-file", &args);
    Ok(suggested_file_stem(&named))
}

const fn extension_of(format: FileFormat) -> &'static str {
    match format {
        FileFormat::Png => "png",
        FileFormat::Jpg => "jpg",
        FileFormat::Webp | FileFormat::WebpLossless => "webp",
        FileFormat::Lkmap => "lkmap",
    }
}
