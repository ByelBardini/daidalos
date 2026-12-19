//! A linha "Tinta" da barra do objeto (telas `#objeto-tingido`,
//! `#objetos-grupo` e `#proximo-objeto-tingido`): a amostra que abre o seletor
//! de cor, a intensidade e "Tirar tinta".

use daidalos_core::document::Color;
use dioxus::prelude::*;

use super::ColorPopover;
use super::bar_slider::{BarSlider, Track};
use crate::editor::object_selection::{ObjectTint, TintEdit};
use crate::i18n::use_translator;

/// A linha da tinta de `tint`. A amostra fica riscada sem tinta ou com cores
/// diferentes; a intensidade mostra o valor enquanto se arrasta e o entrega ao
/// soltar. `group_button` (Agrupar ou Desagrupar) fecha a linha.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::ObjectTintControls;
/// use daidalos_app::editor::object_selection::ObjectTint;
/// use daidalos_app::i18n::Translator;
/// use dioxus::prelude::*;
///
/// fn row() -> Element {
///     rsx! { ObjectTintControls { tint: ObjectTint::single(None), on_change: |_| {} } }
/// }
/// # let mut dom = VirtualDom::new(row);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Tinta"));
/// ```
#[component]
pub fn ObjectTintControls(
    tint: ObjectTint,
    on_change: EventHandler<TintEdit>,
    group_button: Option<Element>,
) -> Element {
    let translator = use_translator();
    rsx! {
        div { class: "object-bar__row object-bar__tint",
            span { class: "style-bar__label", {translator.tr("object-tint")} }
            TintSwatch { tint, on_change }
            span { class: "style-bar__label", {translator.tr("object-tint-strength")} }
            TintStrengthSlider { percent: tint.percent, on_change }
            if tint.tinted {
                button {
                    r#type: "button",
                    class: "text-button",
                    "data-action": "clear-tint",
                    onclick: move |_| on_change.call(TintEdit::Clear),
                    {translator.tr("object-tint-clear")}
                }
            }
            {group_button}
        }
    }
}

/// A amostra e, aberto, o seletor só de cor.
#[component]
fn TintSwatch(tint: ObjectTint, on_change: EventHandler<TintEdit>) -> Element {
    let mut open = use_signal(|| false);
    let label = use_translator().tr("object-tint-color");
    let class = if tint.color.is_some() {
        "style-swatch"
    } else {
        "style-swatch style-swatch--untinted"
    };
    let style = tint
        .color
        .map(|color| format!("background-color: {}", color.to_hex()));
    rsx! {
        span { class: "style-bar__color",
            button {
                r#type: "button",
                class,
                style,
                aria_label: label.clone(),
                aria_haspopup: "dialog",
                aria_expanded: open().to_string(),
                onclick: move |_| open.set(!open()),
            }
            if open() {
                ColorPopover {
                    label: label.clone(),
                    color: tint.color.unwrap_or(Color::rgb(255, 255, 255)),
                    mixed: tint.mixed_color,
                    on_pick: move |color| on_change.call(TintEdit::Color(color)),
                    on_close: move |()| open.set(false),
                }
            }
        }
    }
}

/// O deslizante e o valor ao lado; `percent` `None` é a seleção mista.
#[component]
fn TintStrengthSlider(percent: Option<f32>, on_change: EventHandler<TintEdit>) -> Element {
    let translator = use_translator();
    let mut sliding = use_signal(|| None::<f32>);
    let shown = sliding().or(percent);
    let text = shown.map_or_else(|| "—".to_owned(), |value| format!("{value:.0} %"));
    let track = Track {
        label: translator.tr("object-tint-strength-slider"),
        min: 0.0,
        max: 100.0,
        step: 1.0,
        value: shown.unwrap_or(0.0),
    };
    rsx! {
        BarSlider {
            track,
            on_slide: move |value| sliding.set(Some(value)),
            on_release: move |value| {
                sliding.set(None);
                on_change.call(TintEdit::Strength(value));
            },
        }
        span { class: "object-bar__value", {text} }
    }
}

#[cfg(test)]
mod tests;
