//! As linhas sob os campos: o tamanho da imagem, o aviso e o erro.

use daidalos_core::export::{ImageSize, RegionError, SizeVerdict};
use dioxus::prelude::*;

use crate::editor::export_options::{ExportRefusal, ExportSummary, FormatChoice};
use crate::i18n::number::format_number;
use crate::i18n::{MessageArg, Translator, use_translator};

const BYTES_PER_GIGABYTE: f64 = 1_073_741_824.0;

#[component]
pub(super) fn SummaryLines(
    format: FormatChoice,
    summary: Result<ExportSummary, ExportRefusal>,
    busy: bool,
) -> Element {
    let translator = use_translator();
    let (size, warning, error) = match &summary {
        Ok(ready) => (
            Some(size_text(&translator, ready)),
            large_text(&translator, ready),
            over_format_text(&translator, format, ready),
        ),
        Err(refusal) => (None, None, refusal_text(&translator, refusal)),
    };
    rsx! {
        if let Some(text) = size {
            p { class: "export__size", "{text}" }
        }
        if let Some(text) = warning {
            p { class: "export__warning", role: "status", "{text}" }
        }
        if let Some(text) = error {
            p { class: "export__error", role: "alert", "{text}" }
        }
        if busy {
            p { class: "export__warning", role: "status", {translator.tr("export-busy")} }
        }
    }
}

fn size_text(translator: &Translator, ready: &ExportSummary) -> String {
    let key = if ready.legend {
        "export-size-legend"
    } else {
        "export-size"
    };
    translator.tr_with(
        key,
        &[
            ("columns", MessageArg::from(ready.area.columns())),
            ("rows", MessageArg::from(ready.area.rows())),
            ("width", MessageArg::from(ready.size.width)),
            ("height", MessageArg::from(ready.size.height)),
        ],
    )
}

fn large_text(translator: &Translator, ready: &ExportSummary) -> Option<String> {
    if ready.verdict != SizeVerdict::Large {
        return None;
    }
    let args = [
        ("side", longest_side(ready.size)),
        ("gigabytes", MessageArg::from(gigabytes(ready.size))),
    ];
    Some(translator.tr_with("export-large", &args))
}

fn over_format_text(
    translator: &Translator,
    format: FormatChoice,
    ready: &ExportSummary,
) -> Option<String> {
    let SizeVerdict::OverFormat { max_side } = ready.verdict else {
        return None;
    };
    // O PNG não tem limite de lado: só sobram o JPG e o WebP.
    let key = match format {
        FormatChoice::Jpeg => "export-over-jpg",
        FormatChoice::Png | FormatChoice::Webp | FormatChoice::Lorkarium => "export-over-webp",
    };
    Some(translator.tr_with(key, &[("side", MessageArg::from(max_side))]))
}

/// "outro" recusado não tem texto aqui: o erro fica no próprio campo.
pub(super) fn refusal_text(translator: &Translator, refusal: &ExportRefusal) -> Option<String> {
    let ExportRefusal::Region(region) = refusal else {
        return None;
    };
    Some(match *region {
        RegionError::Empty => translator.tr("export-empty"),
        RegionError::NoMarkedArea => translator.tr("export-no-marked-area"),
        RegionError::TooLarge { columns, rows } => translator.tr_with(
            "export-too-large",
            &[
                ("columns", MessageArg::from(columns)),
                ("rows", MessageArg::from(rows)),
            ],
        ),
        RegionError::OutOfCellRange(_) => translator.tr("export-out-of-range"),
    })
}

fn longest_side(size: ImageSize) -> MessageArg {
    MessageArg::from(size.width.max(size.height))
}

/// A memória em GB (2^30 bytes) com uma casa, como "1,3".
fn gigabytes(size: ImageSize) -> String {
    // Uma imagem fina passa do limite de lado com quase nada de memória:
    // "0,0 GB" mentiria.
    let bytes = u32::try_from(size.memory_bytes() / 1024).map_or(f64::MAX, f64::from) * 1024.0;
    format_number((bytes / BYTES_PER_GIGABYTE).max(0.1), 1)
}
