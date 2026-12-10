//! A barra "Dispersão" sobre o viewport (tela `#dispersao`): raio, densidade,
//! faixa de escala e o giro ao acaso.

use dioxus::prelude::*;

use super::bar_number::BarNumber;
use super::bar_slider::{BarSlider, Track};
use crate::components::CheckboxField;
use crate::editor::scatter_painting::ScatterBrush;
use crate::i18n::number::{format_number, natural_fraction_digits};
use crate::i18n::{Translator, use_translator};

/// A barra do pincel. Cada mexida avisa o pincel inteiro já preso nas faixas.
/// O mouse, a roda e as setas ficam na barra (não pintam nem movem o mapa).
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::ScatterBar;
/// use daidalos_app::editor::scatter_painting::ScatterBrush;
/// use daidalos_app::i18n::Translator;
/// use dioxus::prelude::*;
///
/// fn bar() -> Element {
///     rsx! { ScatterBar { brush: ScatterBrush::default(), on_change: |_| {} } }
/// }
/// # let mut dom = VirtualDom::new(bar);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Escala máxima"));
/// ```
#[component]
pub fn ScatterBar(brush: ScatterBrush, on_change: EventHandler<ScatterBrush>) -> Element {
    let translator = use_translator();
    let title = translator.tr("scatter-bar-title");
    let (low, high) = brush.scales();
    rsx! {
        div {
            class: "style-bar object-bar",
            role: "toolbar",
            aria_label: title.clone(),
            onmousedown: move |event| event.stop_propagation(),
            onmousemove: move |event| event.stop_propagation(),
            ondoubleclick: move |event| event.stop_propagation(),
            onwheel: move |event| event.stop_propagation(),
            onkeydown: move |event| {
                let arrows = [Key::ArrowLeft, Key::ArrowRight, Key::ArrowUp, Key::ArrowDown];
                if arrows.contains(&event.key()) {
                    event.stop_propagation();
                }
            },
            span { class: "style-bar__title", "{title}" }
            span { class: "style-bar__divider" }
            Strength { brush, on_change }
            div { class: "style-bar__group",
                span { class: "style-bar__label", {translator.tr("object-bar-scale")} }
                BarSlider {
                    track: scale_track(&translator, "scatter-bar-scale-min", low),
                    on_slide: move |value: f32| on_change.call(brush.with_scale_min(percent(value))),
                }
                BarSlider {
                    track: scale_track(&translator, "scatter-bar-scale-max", high),
                    on_slide: move |value: f32| on_change.call(brush.with_scale_max(percent(value))),
                }
                BarNumber {
                    track: scale_track(&translator, "scatter-bar-scale-min", low),
                    shown: "{low}",
                    on_commit: move |value: f32| on_change.call(brush.with_scale_min(percent(value))),
                }
                span { class: "object-bar__value", "–" }
                BarNumber {
                    track: scale_track(&translator, "scatter-bar-scale-max", high),
                    shown: "{high}",
                    unit: translator.tr("bar-number-percent"),
                    on_commit: move |value: f32| on_change.call(brush.with_scale_max(percent(value))),
                }
                CheckboxField {
                    checked: brush.random_rotation(),
                    label: translator.tr("scatter-bar-random-rotation"),
                    onchange: move |on| on_change.call(brush.with_random_rotation(on)),
                }
            }
        }
    }
}

/// Raio e densidade.
#[component]
fn Strength(brush: ScatterBrush, on_change: EventHandler<ScatterBrush>) -> Element {
    let translator = use_translator();
    let radius = f64::from(brush.radius());
    let shown = format_number(radius, natural_fraction_digits(radius, 1));
    let radius_track = Track {
        label: translator.tr("scatter-bar-radius"),
        min: ScatterBrush::MIN_RADIUS,
        max: ScatterBrush::MAX_RADIUS,
        step: 0.5,
        value: brush.radius(),
    };
    let density_track = Track {
        label: translator.tr("scatter-bar-density"),
        min: 1.0,
        max: f32::from(ScatterBrush::MAX_DENSITY),
        step: 1.0,
        value: f32::from(brush.density()),
    };
    let set_density = use_callback(move |value: f32| {
        // `as` truncaria: o texto inteiro do controle vira u8.
        let density = format!("{value:.0}").parse().unwrap_or(1);
        on_change.call(brush.with_density(density));
    });
    rsx! {
        div { class: "style-bar__group",
            span { class: "style-bar__label", "{radius_track.label}" }
            BarSlider {
                track: radius_track.clone(),
                on_slide: move |value| on_change.call(brush.with_radius(value)),
            }
            BarNumber {
                track: radius_track,
                shown,
                on_commit: move |value| on_change.call(brush.with_radius(value)),
            }
            span { class: "style-bar__label", "{density_track.label}" }
            BarSlider {
                track: density_track.clone(),
                on_slide: set_density,
            }
            BarNumber {
                track: density_track,
                shown: "{brush.density()}",
                on_commit: set_density,
            }
        }
    }
}

fn scale_track(translator: &Translator, key: &str, value: u16) -> Track {
    Track {
        label: translator.tr(key),
        min: f32::from(ScatterBrush::MIN_SCALE),
        max: f32::from(ScatterBrush::MAX_SCALE),
        step: 10.0,
        value: f32::from(value),
    }
}

fn percent(value: f32) -> u16 {
    format!("{value:.0}")
        .parse()
        .unwrap_or(ScatterBrush::MIN_SCALE)
}
