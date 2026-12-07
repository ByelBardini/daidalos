//! O seletor de cor que abre sob a amostra da barra de estilo: o quadrado de
//! saturação e brilho e a barra de matiz (arrastáveis), o campo `#rrggbb` e
//! as 8 cores de mapa. Com a pintura da parte (`paint`), ganha as abas
//! Cor | Textura. Fecha no Esc ou num clique fora.

use daidalos_core::document::{Color, Paint};
use dioxus::prelude::*;

use super::hsv::{Hsv, track_fraction};
use super::shape_style::MAP_PALETTE;
use super::texture_tab::{PaintTab, PaintTabs, TextureTab};
use crate::components::{FormMessage, FormMessageTone};
use crate::i18n::use_translator;

/// A largura em pixels do quadrado e da barra (a do conteúdo do popover, no
/// `theme.css`).
const TRACK_WIDTH: f64 = 224.0;
/// A altura em pixels do quadrado.
const SQUARE_HEIGHT: f64 = 148.0;

/// O trilho que o arraste move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Track {
    Square,
    Hue,
}

/// Um arraste em curso: o trilho e o canto de cima à esquerda dele na janela,
/// para o ponto continuar valendo quando o mouse sai do trilho.
#[derive(Debug, Clone, Copy, PartialEq)]
struct TrackDrag {
    track: Track,
    origin: (f64, f64),
}

impl TrackDrag {
    /// `color` com o ponto (`x`, `y`) do trilho, em pixels a partir do canto.
    fn moved(self, color: Hsv, x: f64, y: f64) -> Hsv {
        match self.track {
            Track::Square => color.with_square(
                track_fraction(x, TRACK_WIDTH),
                track_fraction(y, SQUARE_HEIGHT),
            ),
            Track::Hue => color.with_hue_at(track_fraction(x, TRACK_WIDTH)),
        }
    }
}

/// O popover da cor `color`, com o nome `label` ("Cor do preenchimento").
/// Arrastar no quadrado ou na barra mostra a cor ao vivo e a entrega a
/// `on_pick` ao soltar; o hex válido e as cores de mapa entregam na hora.
/// Com `mixed`, o hex começa vazio ("várias"). Com `paint` (a pintura
/// mostrada), as abas Cor | Textura aparecem e a escolha de textura vai a
/// `on_paint`; `known` são as pinturas da forma, de onde saem as texturas
/// importadas. Esc ou um clique fora chamam `on_close`.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::ColorPopover;
/// use daidalos_app::i18n::Translator;
/// use daidalos_core::document::Color;
/// use dioxus::prelude::*;
///
/// fn popover() -> Element {
///     rsx! {
///         ColorPopover {
///             label: "Cor do preenchimento",
///             color: Color::rgb(0x8a, 0x82, 0x73),
///             on_pick: |_| {},
///             on_close: |()| {},
///         }
///     }
/// }
/// # let mut dom = VirtualDom::new(popover);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("value=\"#8a8273\""));
/// ```
#[component]
pub fn ColorPopover(
    #[props(into)] label: String,
    color: Color,
    #[props(default)] mixed: bool,
    #[props(default)] paint: Option<Paint>,
    #[props(default)] known: Vec<Paint>,
    #[props(default)] on_paint: EventHandler<Paint>,
    on_pick: EventHandler<Color>,
    on_close: EventHandler<()>,
) -> Element {
    let shown = use_signal(|| Hsv::of(color));
    let drag = use_signal(|| None::<TrackDrag>);
    let picked = use_signal(|| !mixed);
    let tab = use_signal(|| PaintTab::opening(paint.as_ref(), mixed));
    let on_texture = tab() == PaintTab::Texture;
    let pick = use_callback(move |color: Color| {
        let (mut shown, mut picked) = (shown, picked);
        shown.set(Hsv::of(color));
        picked.set(true);
        on_pick.call(color);
    });
    rsx! {
        div {
            class: "color-popover__backdrop",
            aria_hidden: true.to_string(),
            onmousedown: move |event| {
                event.stop_propagation();
                on_close.call(());
            },
        }
        div {
            class: if on_texture { "color-popover texture-popover" } else { "color-popover" },
            role: "dialog",
            aria_label: label,
            tabindex: "-1",
            onmounted: |event| async move {
                if let Err(error) = event.set_focus(true).await {
                    tracing::warn!(?error, "color popover did not take the focus");
                }
            },
            onmousedown: move |event| event.stop_propagation(),
            onkeydown: move |event: KeyboardEvent| {
                // As teclas aqui são do seletor, nunca atalhos do editor.
                event.stop_propagation();
                if event.key() == Key::Escape {
                    on_close.call(());
                }
            },
            if paint.is_some() {
                PaintTabs { tab }
            }
            if on_texture {
                TextureTab { paint: paint.filter(|_| !mixed), known, on_paint }
            } else {
                ColorTracks { shown, drag, picked }
                HexRow { shown: shown().to_color(), blank: !picked(), on_pick: pick }
                PresetGrid { current: picked().then(|| shown().to_color()), on_pick: pick }
            }
        }
        if drag().is_some() {
            DragCapture { shown, drag, on_pick }
        }
    }
}

/// O quadrado de saturação e brilho e a barra de matiz; apertar num deles
/// começa o arraste ali.
#[component]
fn ColorTracks(
    shown: Signal<Hsv>,
    drag: Signal<Option<TrackDrag>>,
    picked: Signal<bool>,
) -> Element {
    let translator = use_translator();
    let hsv = shown();
    let start = move |track: Track, event: MouseEvent| {
        let (mut shown, mut drag, mut picked) = (shown, drag, picked);
        let inside = event.element_coordinates();
        let page = event.client_coordinates();
        let grab = TrackDrag {
            track,
            origin: (page.x - inside.x, page.y - inside.y),
        };
        shown.set(grab.moved(shown(), inside.x, inside.y));
        picked.set(true);
        drag.set(Some(grab));
    };
    let square_left = hsv.saturation * 100.0;
    let square_top = (1.0 - hsv.value) * 100.0;
    let hue_left = hsv.hue / 3.6;
    rsx! {
        div {
            class: "color-popover__square",
            aria_label: translator.tr("editor-color-square"),
            style: "background-color: hsl({hsv.hue}, 100%, 50%)",
            onmousedown: move |event| start(Track::Square, event),
            span {
                class: "color-popover__knob",
                style: "left: {square_left}%; top: {square_top}%",
            }
        }
        div {
            class: "color-popover__hue",
            aria_label: translator.tr("editor-color-hue"),
            onmousedown: move |event| start(Track::Hue, event),
            span {
                class: "color-popover__hue-knob",
                style: "left: {hue_left}%; background-color: hsl({hsv.hue}, 100%, 50%)",
            }
        }
    }
}

/// A camada da janela inteira durante o arraste: segue o mouse mesmo fora do
/// trilho e, ao soltar (ou se o botão já foi solto fora da janela), entrega a
/// cor do ponto.
#[component]
fn DragCapture(
    shown: Signal<Hsv>,
    drag: Signal<Option<TrackDrag>>,
    on_pick: EventHandler<Color>,
) -> Element {
    let follow = move |event: &MouseEvent| {
        let (mut shown, Some(grab)) = (shown, drag()) else {
            return;
        };
        let page = event.client_coordinates();
        shown.set(grab.moved(shown(), page.x - grab.origin.0, page.y - grab.origin.1));
    };
    let finish = move || {
        let mut drag = drag;
        drag.set(None);
        on_pick.call(shown().to_color());
    };
    rsx! {
        div {
            class: "color-popover__capture",
            onmousemove: move |event| {
                event.stop_propagation();
                if event.held_buttons().is_empty() {
                    finish();
                    return;
                }
                follow(&event);
            },
            onmouseup: move |event| {
                event.stop_propagation();
                follow(&event);
                finish();
            },
        }
    }
}

/// A amostra da cor e o campo `#rrggbb`. O campo mostra o que foi digitado
/// enquanto não é uma cor (marcado, com a forma esperada); `blank` o deixa
/// vazio com "várias".
#[component]
fn HexRow(shown: Color, blank: bool, on_pick: EventHandler<Color>) -> Element {
    let translator = use_translator();
    let mut typing = use_signal(|| None::<String>);
    let hex = shown.to_hex();
    let value = typing().unwrap_or_else(|| if blank { String::new() } else { hex.clone() });
    let invalid = typing().is_some();
    rsx! {
        div { class: "color-popover__hex",
            span { class: "color-popover__preview", style: "background-color: {hex}" }
            input {
                class: "text-input",
                r#type: "text",
                spellcheck: "false",
                value,
                placeholder: if blank { translator.tr("editor-shape-color-mixed") },
                aria_label: translator.tr("editor-color-hex"),
                aria_invalid: invalid.to_string(),
                oninput: move |event: FormEvent| {
                    let typed = event.value();
                    match Color::from_hex(typed.trim()) {
                        Ok(picked) => {
                            typing.set(None);
                            on_pick.call(picked);
                        }
                        Err(_) => typing.set(Some(typed)),
                    }
                },
            }
        }
        if invalid {
            FormMessage { tone: FormMessageTone::Error, text: translator.tr("editor-shape-hex-invalid") }
        }
    }
}

/// As 8 cores de mapa; a igual a `current` fica marcada.
#[component]
fn PresetGrid(current: Option<Color>, on_pick: EventHandler<Color>) -> Element {
    let translator = use_translator();
    rsx! {
        div { class: "color-popover__presets",
            for (swatch, key) in MAP_PALETTE {
                button {
                    key: "{key}",
                    class: "color-popover__preset",
                    r#type: "button",
                    style: "background-color: {swatch.to_hex()}",
                    aria_label: translator.tr(key),
                    title: translator.tr(key),
                    aria_pressed: (current == Some(swatch)).to_string(),
                    onclick: move |_| on_pick.call(swatch),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
