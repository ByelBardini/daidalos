//! O controle deslizante das barras sobre o viewport (Dispersão e Luz) e do
//! popover do grid.

use dioxus::prelude::*;

/// Um controle deslizante: nome, faixa e valor atual.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Track {
    pub(super) label: String,
    pub(super) min: f32,
    pub(super) max: f32,
    pub(super) step: f32,
    pub(super) value: f32,
}

/// `on_slide` recebe cada posição do arraste; `on_release`, a do soltar.
#[component]
pub(super) fn BarSlider(
    track: Track,
    #[props(default)] disabled: bool,
    on_slide: EventHandler<f32>,
    #[props(default)] on_release: Option<EventHandler<f32>>,
) -> Element {
    let fill = (track.value - track.min) / (track.max - track.min) * 100.0;
    rsx! {
        input {
            class: "slider object-bar__slider",
            r#type: "range",
            disabled,
            min: "{track.min}",
            max: "{track.max}",
            step: "{track.step}",
            value: "{track.value}",
            style: "--slider-fill: {fill}%",
            aria_label: track.label.clone(),
            oninput: move |event: FormEvent| {
                if let Ok(value) = event.value().parse() {
                    on_slide.call(value);
                }
            },
            onchange: move |event: FormEvent| {
                if let (Some(release), Ok(value)) = (on_release, event.value().parse()) {
                    release.call(value);
                }
            },
        }
    }
}
