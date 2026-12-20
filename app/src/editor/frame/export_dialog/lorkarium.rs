//! As linhas sob os campos no formato Lorkarium: o que vai no arquivo, o que
//! fica de fora e a recusa.

use daidalos_core::document::MapDocument;
use daidalos_core::export::{LorkariumError, LorkariumSummary, RegionError};
use daidalos_core::geometry::PixelsPerCell;
use dioxus::prelude::*;

use super::summary::refusal_text;
use crate::editor::export_options::{ExportForm, ExportRefusal, LorkariumRefusal};
use crate::i18n::{MessageArg, Translator, use_translator};

/// Os textos já prontos: o erro do core não é `PartialEq` para ser prop.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct LorkariumTexts {
    size: Option<String>,
    warnings: Vec<String>,
    error: Option<String>,
}

pub(super) fn lorkarium_lines(
    translator: &Translator,
    form: &ExportForm,
    map: &MapDocument,
) -> LorkariumTexts {
    match form.lorkarium_summary(map) {
        Ok(found) => {
            let requested = form.pixels_per_cell().ok();
            let warnings = [
                reduced_text(translator, requested, &found),
                left_out_text(translator, &found),
            ];
            LorkariumTexts {
                size: Some(size_text(translator, &found)),
                warnings: warnings.into_iter().flatten().collect(),
                error: None,
            }
        }
        Err(refusal) => LorkariumTexts {
            error: error_text(translator, &refusal),
            ..LorkariumTexts::default()
        },
    }
}

#[component]
pub(super) fn LorkariumLines(lines: LorkariumTexts, busy: bool) -> Element {
    let translator = use_translator();
    rsx! {
        if let Some(text) = lines.size {
            p { class: "export__size", "{text}" }
        }
        for text in lines.warnings {
            p { key: "{text}", class: "export__warning", role: "status", "{text}" }
        }
        if let Some(text) = lines.error {
            p { class: "export__error", role: "alert", "{text}" }
        }
        if busy {
            p { class: "export__warning", role: "status", {translator.tr("export-busy")} }
        }
    }
}

fn size_text(translator: &Translator, found: &LorkariumSummary) -> String {
    let grid = translator.tr_with(
        "export-lorkarium-size",
        &[
            ("columns", MessageArg::from(found.columns)),
            ("rows", MessageArg::from(found.rows)),
            ("width", MessageArg::from(found.size.width)),
            ("height", MessageArg::from(found.size.height)),
        ],
    );
    let counts = [
        ("export-lorkarium-walls", found.walls),
        ("export-lorkarium-doors", found.doors),
        ("export-lorkarium-windows", found.windows),
        ("export-lorkarium-lights", found.lights),
        ("export-lorkarium-tokens", found.tokens),
    ];
    counts.into_iter().fold(grid, |line, (key, count)| {
        format!("{line} · {}", counted(translator, key, count))
    })
}

fn counted(translator: &Translator, key: &str, count: usize) -> String {
    let count = MessageArg::from(u32::try_from(count).unwrap_or(u32::MAX));
    translator.tr_with(key, &[("count", count)])
}

fn reduced_text(
    translator: &Translator,
    requested: Option<PixelsPerCell>,
    found: &LorkariumSummary,
) -> Option<String> {
    let effective = found.pixels_per_cell.get();
    requested.filter(|asked| asked.get() > effective)?;
    let pixels = MessageArg::from(format!("{:.0}", effective.floor()));
    Some(translator.tr_with("export-lorkarium-reduced", &[("pixels", pixels)]))
}

fn left_out_text(translator: &Translator, found: &LorkariumSummary) -> Option<String> {
    let key = match (found.light_areas > 0, found.magic_darkness > 0) {
        (false, false) => return None,
        (false, true) => return Some(translator.tr("export-lorkarium-darkness")),
        (true, false) => "export-lorkarium-areas",
        (true, true) => "export-lorkarium-areas-darkness",
    };
    Some(counted(translator, key, found.light_areas))
}

/// "outro" recusado não tem texto aqui: o erro fica no próprio campo.
fn error_text(translator: &Translator, refusal: &LorkariumRefusal) -> Option<String> {
    let LorkariumRefusal::Map(error) = refusal else {
        return None;
    };
    match *error {
        LorkariumError::TooManyCells { columns, rows }
        | LorkariumError::Region(RegionError::TooLarge { columns, rows }) => {
            Some(too_large_text(translator, columns, rows))
        }
        LorkariumError::Region(region) => refusal_text(translator, &ExportRefusal::Region(region)),
        LorkariumError::TooManyWalls { walls } => Some(counted(
            translator,
            "export-lorkarium-too-many-walls",
            walls,
        )),
        LorkariumError::TooManySegments { segments } => Some(counted(
            translator,
            "export-lorkarium-too-many-segments",
            segments,
        )),
        LorkariumError::TooManyLights { lights } => Some(counted(
            translator,
            "export-lorkarium-too-many-lights",
            lights,
        )),
        LorkariumError::TooManyTokens { tokens } => Some(counted(
            translator,
            "export-lorkarium-too-many-tokens",
            tokens,
        )),
        LorkariumError::TooManyTokenImages { images } => Some(counted(
            translator,
            "export-lorkarium-too-many-token-images",
            images,
        )),
        // Só a geração do arquivo dá estes; o resumo não desenha.
        LorkariumError::BackgroundTooHeavy { .. } | LorkariumError::Export(_) => None,
    }
}

fn too_large_text(translator: &Translator, columns: u32, rows: u32) -> String {
    translator.tr_with(
        "export-lorkarium-too-large",
        &[
            ("columns", MessageArg::from(columns)),
            ("rows", MessageArg::from(rows)),
        ],
    )
}
