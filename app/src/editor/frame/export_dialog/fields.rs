//! Os campos do diálogo de exportar. Cada um lê e escreve no mesmo
//! [`ExportForm`].

use daidalos_core::document::{LayerContent, LayerId, MapDocument};
use daidalos_core::export::{AreaChoice, Quality};
use dioxus::prelude::*;

use super::ExportDialogEvent;
use crate::components::{CheckboxField, SecondaryButton, SecondaryButtonSize, TextButton};
use crate::editor::export_options::offers_in_export;
use crate::editor::export_options::{ExportForm, FormatChoice, PIXEL_PRESETS};
use crate::i18n::{MessageArg, use_translator};

const FORMATS: [(FormatChoice, &str); 4] = [
    (FormatChoice::Png, "export-format-png"),
    (FormatChoice::Jpeg, "export-format-jpg"),
    (FormatChoice::Webp, "export-format-webp"),
    (FormatChoice::Lorkarium, "export-format-lorkarium"),
];

/// Uma opção de um `.segmented`.
#[component]
fn Choice(
    label: String,
    checked: bool,
    #[props(default)] disabled: bool,
    on_pick: EventHandler<()>,
) -> Element {
    rsx! {
        button {
            class: "segmented__option",
            r#type: "button",
            role: "radio",
            aria_checked: checked.to_string(),
            aria_label: label.clone(),
            disabled,
            onclick: move |_| on_pick.call(()),
            "{label}"
        }
    }
}

/// PNG, JPG, WebP ou Lorkarium; a qualidade só no que tem perdas, "Sem perdas" só no WebP.
#[component]
pub(super) fn FormatFields(mut form: Signal<ExportForm>) -> Element {
    let translator = use_translator();
    let choices = form.read().choices;
    let lossy = match choices.format {
        FormatChoice::Png | FormatChoice::Lorkarium => false,
        FormatChoice::Jpeg => true,
        FormatChoice::Webp => !choices.lossless,
    };
    rsx! {
        div { class: "export__field",
            span { class: "export__label", {translator.tr("export-format")} }
            div { class: "segmented", role: "radiogroup", aria_label: translator.tr("export-format"),
                for (format, key) in FORMATS {
                    Choice {
                        key: "{key}",
                        label: translator.tr(key),
                        checked: format == choices.format,
                        on_pick: move |()| form.write().choices.format = format,
                    }
                }
            }
        }
        if lossy {
            QualityField { form }
        }
        if choices.format == FormatChoice::Webp {
            CheckboxField {
                checked: choices.lossless,
                label: translator.tr("export-lossless"),
                onchange: move |lossless| form.write().choices.lossless = lossless,
            }
        }
    }
}

#[component]
fn QualityField(mut form: Signal<ExportForm>) -> Element {
    let translator = use_translator();
    let quality = form.read().choices.quality.get();
    rsx! {
        div { class: "export__field",
            span { class: "export__label", {translator.tr("export-quality")} }
            div { class: "export__row",
                input {
                    class: "slider",
                    r#type: "range",
                    min: "1",
                    max: "100",
                    step: "1",
                    value: "{quality}",
                    style: "--slider-fill: {quality}%",
                    aria_label: translator.tr("export-quality"),
                    oninput: move |event: FormEvent| {
                        if let Some(next) = parse_quality(&event.value()) {
                            form.write().choices.quality = next;
                        }
                    },
                }
                span { class: "slider__value mono", "{quality}" }
            }
        }
    }
}

/// O valor do `input[type=range]` como [`Quality`]; fora de 1..=100, `None`.
fn parse_quality(value: &str) -> Option<Quality> {
    Quality::new(value.trim().parse().ok()?).ok()
}

/// Os valores prontos e "outro", que recusa no próprio campo.
#[component]
pub(super) fn PixelFields(mut form: Signal<ExportForm>) -> Element {
    let translator = use_translator();
    let current = form.read();
    let preset = current.chosen_preset();
    let typed = current.custom_pixels().to_owned();
    let refused = current.pixels_per_cell().is_err();
    rsx! {
        div { class: "export__field",
            span { class: "export__label", {translator.tr("export-pixels")} }
            div { class: "export__row",
                div { class: "segmented", role: "radiogroup", aria_label: translator.tr("export-pixels"),
                    for value in PIXEL_PRESETS {
                        Choice {
                            key: "{value}",
                            label: value.to_string(),
                            checked: preset == Some(value),
                            on_pick: move |()| form.write().choose_preset(value),
                        }
                    }
                }
                input {
                    class: "text-input export__other",
                    r#type: "text",
                    inputmode: "numeric",
                    maxlength: "4",
                    value: "{typed}",
                    placeholder: translator.tr("export-pixels-other"),
                    aria_label: translator.tr("export-pixels-other-label"),
                    aria_invalid: refused.to_string(),
                    oninput: move |event: FormEvent| form.write().type_pixels(&event.value()),
                }
            }
            if refused {
                p { class: "form-field__error", role: "alert", {translator.tr("export-pixels-refused")} }
            }
        }
    }
}

/// "Todo o conteúdo" ou "Área marcada", e as ações sobre a área do mapa.
#[component]
pub(super) fn AreaField(
    mut form: Signal<ExportForm>,
    marked: bool,
    locked: bool,
    on_event: EventHandler<ExportDialogEvent>,
) -> Element {
    let translator = use_translator();
    // `marked` vem do mapa e muda sem o formulário: sem área, é o conteúdo.
    let content = !marked || form.read().chosen_area() == AreaChoice::Content;
    let mark_key = if marked {
        "export-area-adjust"
    } else {
        "export-area-mark"
    };
    rsx! {
        div { class: "export__field",
            span { class: "export__label", {translator.tr("export-area")} }
            div { class: "segmented", role: "radiogroup", aria_label: translator.tr("export-area"),
                Choice {
                    label: translator.tr("export-area-content"),
                    checked: content,
                    on_pick: move |()| form.write().set_area(AreaChoice::Content),
                }
                Choice {
                    label: translator.tr("export-area-marked"),
                    checked: !content,
                    disabled: !marked,
                    on_pick: move |()| form.write().set_area(AreaChoice::Marked),
                }
            }
            // O `fieldset` desligado desliga os botões dentro dele.
            fieldset { class: "export__row export__area-actions", disabled: locked,
                SecondaryButton {
                    label: translator.tr(mark_key),
                    size: SecondaryButtonSize::Small,
                    onclick: move |_| on_event.call(ExportDialogEvent::MarkArea),
                }
                if marked {
                    TextButton {
                        label: translator.tr("export-area-remove"),
                        onclick: move |_| on_event.call(ExportDialogEvent::ClearArea),
                    }
                }
            }
        }
    }
}

/// "Imagem do mestre", só com nota à vista; marcada, avisa o que vai no arquivo.
#[component]
pub(super) fn MasterField(mut form: Signal<ExportForm>, notes: usize) -> Element {
    let translator = use_translator();
    let checked = form.read().master();
    let count = MessageArg::from(u32::try_from(notes).unwrap_or(u32::MAX));
    rsx! {
        if notes > 0 {
            div { class: "export__field",
                CheckboxField {
                    checked,
                    label: translator.tr("export-master"),
                    onchange: move |master| form.write().set_master(master),
                }
                if checked {
                    p { class: "export__hint", role: "status",
                        {translator.tr_with("export-master-hint", &[("count", count)])}
                    }
                }
            }
        }
    }
}

/// As camadas, a de cima primeiro, e o que mais vai na imagem.
#[component]
pub(super) fn LayerFields(mut form: Signal<ExportForm>, map: MapDocument) -> Element {
    let translator = use_translator();
    let choices = form.read().choices;
    let grid = form.read().grid();
    // O Lorkarium desenha o grid e a luz dele: daqui só vai se o grid aparece.
    let lorkarium = choices.format == FormatChoice::Lorkarium;
    let (section, grid_label) = if lorkarium {
        ("export-in-lorkarium", "export-grid-show")
    } else {
        ("export-in-image", "export-grid")
    };
    rsx! {
        span { class: "export__label", {translator.tr("export-layers")} }
        for layer in map.layers().iter().rev().filter(|layer| offers_in_export(layer)) {
            LayerRow {
                key: "{layer.id():?}",
                form,
                id: layer.id(),
                name: layer.name().as_str(),
                tokens: lorkarium && matches!(layer.content(), LayerContent::Objects { .. }),
            }
        }
        if lorkarium && offers_tokens(&form.read(), &map) {
            p { class: "export__tokens-hint", {translator.tr("export-tokens-hint")} }
        }
        span { class: "export__label", {translator.tr(section)} }
        CheckboxField {
            checked: grid,
            label: translator.tr(grid_label),
            onchange: move |grid| form.write().set_grid(grid),
        }
        if map.lighting().enabled && !lorkarium {
            CheckboxField {
                checked: choices.lighting,
                label: translator.tr("export-lighting"),
                onchange: move |lighting| form.write().choices.lighting = lighting,
            }
        }
    }
}

/// A camada e, nas de Objetos marcadas no Lorkarium, o botão "Token".
#[component]
fn LayerRow(mut form: Signal<ExportForm>, id: LayerId, name: String, tokens: bool) -> Element {
    let translator = use_translator();
    let included = form.read().includes(id);
    let pressed = form.read().makes_tokens(id);
    let described = [("layer", MessageArg::from(name.as_str()))];
    rsx! {
        div { class: "export__layer",
            CheckboxField {
                checked: included,
                label: name,
                onchange: move |included| form.write().set_layer(id, included),
            }
            if tokens && included {
                button {
                    class: "tag-chip",
                    r#type: "button",
                    "aria-pressed": "{pressed}",
                    "aria-label": translator.tr_with("export-tokens", &described),
                    onclick: move |_| form.write().set_tokens(id, !pressed),
                    {translator.tr("export-tokens-chip")}
                }
            }
        }
    }
}

fn offers_tokens(form: &ExportForm, map: &MapDocument) -> bool {
    map.layers().iter().any(|layer| {
        matches!(layer.content(), LayerContent::Objects { .. }) && form.includes(layer.id())
    })
}
