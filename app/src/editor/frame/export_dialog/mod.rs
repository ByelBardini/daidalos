//! O diálogo "Exportar mapa" (telas `#exportar*`): formato, pixels por célula,
//! área e camadas, com o tamanho final calculado enquanto se escolhe. O modelo
//! e a conta moram em [`crate::editor::export_options`].

mod fields;
mod lorkarium;
mod summary;
#[cfg(test)]
mod tests;

use daidalos_core::document::MapDocument;
use daidalos_core::export::ExportOptions;
use dioxus::prelude::*;

use self::fields::{AreaField, FormatFields, LayerFields, MasterField, PixelFields};
use self::lorkarium::{LorkariumLines, lorkarium_lines};
use self::summary::SummaryLines;
use crate::components::{Dialog, PrimaryButton, PrimaryButtonKind, SecondaryButton};
use crate::editor::export_options::{ExportForm, ExportMemory, FormatChoice, visible_note_count};
use crate::i18n::use_translator;

/// O que o diálogo pede a quem o abriu.
#[derive(Debug, Clone, PartialEq)]
pub enum ExportDialogEvent {
    /// Gerar a imagem com estas opções.
    Export(ExportOptions),
    /// Gerar o `.lkmap` com estas opções.
    ExportLorkarium(ExportOptions),
    /// Ir ao mapa marcar a área, ou ajustar a que existe.
    MarkArea,
    /// Tirar a área marcada do mapa.
    ClearArea,
    /// Fechar sem exportar.
    Close,
}

/// O diálogo de exportar o mapa `map`, preenchido com a `memory` da sessão.
/// Com `busy` há uma exportação rodando e não se começa outra; com `locked`
/// (salvamento parado) a área do mapa não se marca nem se remove.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::ExportDialog;
/// use daidalos_app::i18n::Translator;
/// use daidalos_core::document::{DocumentName, MapDocument};
/// use dioxus::prelude::*;
///
/// fn dialog() -> Element {
///     let name = DocumentName::new("Cripta").expect("a valid name");
///     rsx! { ExportDialog { map: MapDocument::new(name), on_event: |_| {} } }
/// }
/// # let mut dom = VirtualDom::new(dialog);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Exportar mapa"));
/// ```
#[component]
pub fn ExportDialog(
    map: MapDocument,
    #[props(default)] memory: ExportMemory,
    #[props(default)] busy: bool,
    #[props(default)] locked: bool,
    on_event: EventHandler<ExportDialogEvent>,
) -> Element {
    let translator = use_translator();
    let form = use_signal(|| ExportForm::new(&map, memory));
    let current = form.read();
    let lorkarium = current.choices.format == FormatChoice::Lorkarium;
    let confirm = if lorkarium {
        ExportDialogEvent::ExportLorkarium
    } else {
        ExportDialogEvent::Export
    };
    let options = current.options(&map).filter(|_| !busy);
    let blocked = options.is_none();
    rsx! {
        Dialog {
            title_id: "export-title",
            title: translator.tr("export-title"),
            on_close: move |()| on_event.call(ExportDialogEvent::Close),
            div { class: "export",
                div { class: "export__col",
                    FormatFields { form }
                    PixelFields { form }
                    AreaField {
                        form,
                        marked: map.export_area().is_some(),
                        locked,
                        on_event,
                    }
                    if !lorkarium {
                        MasterField { form, notes: visible_note_count(&map) }
                    }
                }
                div { class: "export__col export__col--layers",
                    LayerFields { form, map: map.clone() }
                }
            }
            if lorkarium {
                LorkariumLines { lines: lorkarium_lines(&translator, &current, &map), busy }
            } else {
                SummaryLines { format: current.choices.format, summary: current.summary(&map), busy }
            }
            div { class: "dialog__actions",
                SecondaryButton {
                    label: translator.tr("export-cancel"),
                    onclick: move |_| on_event.call(ExportDialogEvent::Close),
                }
                PrimaryButton {
                    label: translator.tr("export-confirm"),
                    kind: PrimaryButtonKind::Button,
                    inline: true,
                    busy: blocked,
                    onclick: move |_| {
                        if let Some(chosen) = options.clone() {
                            on_event.call(confirm(chosen));
                        }
                    },
                }
            }
        }
    }
}
