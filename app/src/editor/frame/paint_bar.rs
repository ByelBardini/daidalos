//! A barra do Pincel, da Célula e da Borracha, no topo do viewport: a tinta,
//! os controles de largura e desfoque, o tamanho da célula e o modo da
//! borracha. Os valores são os de [`PaintSettings`].

use daidalos_core::document::{BrushWidth, Paint, Softness};
use dioxus::prelude::*;

use super::bar_number::BarNumber;
use super::bar_slider::{BarSlider, Track};
use super::style_bar::{ColorSwatch, SwatchKeys, paint_name};
use super::texture_tab::provide_texture_session;
use crate::editor::map_editing::LayerKind;
use crate::editor::paint_settings::{CellSize, EraserMode, PaintSettings, PaintTool};
use crate::editor::tool::EditorTool;
use crate::i18n::number::{format_number, natural_fraction_digits};
use crate::i18n::{Translator, use_translator};

const PAINT_KEYS: SwatchKeys = SwatchKeys {
    color: "editor-paint-color",
    texture: "editor-paint-texture",
    picker: "editor-paint-picker",
};

/// A barra da ferramenta `tool` com os valores `settings`; cada mudança chama
/// `on_change` com os valores novos. Na Borracha, `layer` (o tipo da camada
/// ativa) diz o que aparece: modos no Chão e nas Paredes, o desfoque só no
/// Chão e, nas outras, só o título. Os eventos da barra não chegam ao
/// viewport.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::PaintBar;
/// use daidalos_app::editor::paint_settings::{PaintSettings, PaintTool};
/// use daidalos_app::i18n::Translator;
/// use dioxus::prelude::*;
///
/// fn bar() -> Element {
///     rsx! {
///         PaintBar { tool: PaintTool::Brush, settings: PaintSettings::default(), on_change: |_| {} }
///     }
/// }
/// # let mut dom = VirtualDom::new(bar);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Desfoque"));
/// ```
#[component]
pub fn PaintBar(
    tool: PaintTool,
    settings: PaintSettings,
    #[props(default = LayerKind::Floor)] layer: LayerKind,
    on_change: EventHandler<PaintSettings>,
) -> Element {
    let translator = use_translator();
    let title = translator.tr(title_key(tool));
    let divided = tool != PaintTool::Eraser || eraser_has_modes(layer);
    let body = match tool {
        PaintTool::Brush => rsx! {
            PaintGroup { settings: settings.clone(), on_change }
            span { class: "style-bar__divider" }
            StrokeGroups { tool, settings, on_change }
        },
        PaintTool::Cell => rsx! {
            PaintGroup { settings: settings.clone(), on_change }
            span { class: "style-bar__divider" }
            CellSizes { settings, on_change }
        },
        PaintTool::Eraser if eraser_has_modes(layer) => rsx! {
            EraserModes { settings: settings.clone(), on_change }
            if settings.eraser_mode == EraserMode::Piece {
                span { class: "style-bar__divider" }
                StrokeGroups { tool, settings, soft: layer == LayerKind::Floor, on_change }
            }
        },
        PaintTool::Eraser => rsx! {},
    };
    rsx! {
        div {
            class: "style-bar paint-bar",
            role: "toolbar",
            aria_label: title.clone(),
            onmousedown: move |event| event.stop_propagation(),
            onmousemove: move |event| event.stop_propagation(),
            ondoubleclick: move |event| event.stop_propagation(),
            onwheel: move |event| event.stop_propagation(),
            onkeydown: move |event| {
                // As setas são do controle em foco, não da câmera.
                let arrows = [Key::ArrowLeft, Key::ArrowRight, Key::ArrowUp, Key::ArrowDown];
                if arrows.contains(&event.key()) {
                    event.stop_propagation();
                }
            },
            span { class: "style-bar__title", "{title}" }
            if divided {
                span { class: "style-bar__divider" }
            }
            {body}
        }
    }
}

/// Se a Borracha tem modos (e largura) numa camada do tipo `layer`: só no
/// Chão e nas Paredes; nas outras sai um item por toque.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::eraser_has_modes;
/// use daidalos_app::editor::map_editing::LayerKind;
///
/// assert!(eraser_has_modes(LayerKind::Walls));
/// assert!(!eraser_has_modes(LayerKind::Notes));
/// ```
#[must_use]
pub const fn eraser_has_modes(layer: LayerKind) -> bool {
    matches!(layer, LayerKind::Floor | LayerKind::Walls)
}

/// A dica do rodapé que a camada e o modo trocam na Borracha. `None` vale a da
/// ferramenta (a Borracha por onde passa no Chão e as outras ferramentas).
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::mode_hint_key;
/// use daidalos_app::editor::map_editing::LayerKind;
/// use daidalos_app::editor::paint_settings::PaintSettings;
/// use daidalos_app::editor::tool::EditorTool;
///
/// let settings = PaintSettings::default();
/// assert_eq!(mode_hint_key(EditorTool::Eraser, LayerKind::Floor, &settings), None);
/// ```
#[must_use]
pub fn mode_hint_key(
    tool: EditorTool,
    layer: LayerKind,
    settings: &PaintSettings,
) -> Option<&'static str> {
    if tool != EditorTool::Eraser {
        return None;
    }
    let by_item = settings.eraser_mode == EraserMode::Item;
    match layer {
        LayerKind::Floor => by_item.then_some("editor-tool-eraser-item-hint"),
        LayerKind::Walls if by_item => Some("editor-tool-eraser-wall-item-hint"),
        LayerKind::Walls => Some("editor-tool-eraser-wall-hint"),
        LayerKind::Objects | LayerKind::Lighting | LayerKind::Notes => {
            Some("editor-tool-eraser-marker-hint")
        }
    }
}

const fn title_key(tool: PaintTool) -> &'static str {
    match tool {
        PaintTool::Brush => EditorTool::Brush.name_key(),
        PaintTool::Cell => EditorTool::PaintCell.name_key(),
        PaintTool::Eraser => EditorTool::Eraser.name_key(),
    }
}

/// A amostra da tinta e o nome dela (textura) ou o hexadecimal.
#[component]
fn PaintGroup(settings: PaintSettings, on_change: EventHandler<PaintSettings>) -> Element {
    let translator = use_translator();
    let mut open = use_signal(|| false);
    provide_texture_session();
    let paint = settings.paint.clone();
    let name = paint_name(&translator, &paint);
    rsx! {
        div { class: "style-bar__group",
            ColorSwatch {
                keys: PAINT_KEYS,
                paint: paint.clone(),
                known: vec![paint],
                expanded: open(),
                on_open: move |next| open.set(next),
                on_paint: move |paint: Paint| {
                    on_change.call(PaintSettings { paint, ..settings.clone() });
                },
            }
            span { class: "style-bar__label", {name} }
        }
    }
}

/// Largura e desfoque: os do pincel ou, na borracha, os dela. Sem `soft`
/// (parede não desfoca), só a largura.
#[component]
fn StrokeGroups(
    tool: PaintTool,
    settings: PaintSettings,
    #[props(default = true)] soft: bool,
    on_change: EventHandler<PaintSettings>,
) -> Element {
    let translator = use_translator();
    let erasing = tool == PaintTool::Eraser;
    let (width, softness) = if erasing {
        (settings.eraser_width, settings.eraser_softness)
    } else {
        (settings.width, settings.softness)
    };
    let current = settings.clone();
    let set_width = use_callback(move |cells: f32| {
        let Ok(width) = BrushWidth::new(cells) else {
            return;
        };
        let mut next = current.clone();
        if erasing {
            next.eraser_width = width;
        } else {
            next.width = width;
        }
        on_change.call(next);
    });
    let set_softness = use_callback(move |percent: f32| {
        let Ok(softness) = Softness::new(percent / 100.0) else {
            return;
        };
        let mut next = settings.clone();
        if erasing {
            next.eraser_softness = softness;
        } else {
            next.softness = softness;
        }
        on_change.call(next);
    });
    rsx! {
        ValueGroup {
            track: width_track(&translator, width),
            shown: decimal(width.get()),
            on_value: set_width,
        }
        if soft {
            span { class: "style-bar__divider" }
            ValueGroup {
                track: softness_track(&translator, softness),
                shown: decimal((softness.get() * 100.0).round()),
                unit: translator.tr("bar-number-percent"),
                on_value: set_softness,
            }
        }
    }
}

/// Um controle da barra: nome, deslizante e o número que também se digita.
#[component]
fn ValueGroup(
    track: Track,
    shown: String,
    #[props(default)] unit: Option<String>,
    on_value: EventHandler<f32>,
) -> Element {
    rsx! {
        div { class: "style-bar__group",
            span { class: "style-bar__label", "{track.label}" }
            BarSlider { track: track.clone(), on_slide: on_value }
            BarNumber { track, shown, unit, on_commit: on_value }
        }
    }
}

fn width_track(translator: &Translator, width: BrushWidth) -> Track {
    Track {
        label: translator.tr("editor-paint-width"),
        min: 0.25,
        max: 10.0,
        step: 0.25,
        value: width.get(),
    }
}

fn softness_track(translator: &Translator, softness: Softness) -> Track {
    Track {
        label: translator.tr("editor-paint-softness"),
        min: 0.0,
        max: 100.0,
        step: 5.0,
        value: (softness.get() * 100.0).round(),
    }
}

/// "2", "1,5", "0,25".
fn decimal(value: f32) -> String {
    let value = f64::from(value);
    format_number(value, natural_fraction_digits(value, 2))
}

/// Os lados do quadrado da Célula.
#[component]
fn CellSizes(settings: PaintSettings, on_change: EventHandler<PaintSettings>) -> Element {
    let translator = use_translator();
    let label = translator.tr("editor-paint-size");
    rsx! {
        div { class: "style-bar__group",
            span { class: "style-bar__label", "{label}" }
            div { class: "segmented", role: "radiogroup", aria_label: label,
                for size in CellSize::ALL {
                    Segment {
                        key: "{size.get()}",
                        option: format!("cell-{}", size.get()),
                        label: size.get().to_string(),
                        checked: settings.cell_size == size,
                        on_pick: {
                            let settings = settings.clone();
                            move |()| on_change.call(PaintSettings { cell_size: size, ..settings.clone() })
                        },
                    }
                }
            }
        }
    }
}

/// "Por onde passa" ou "Item inteiro".
#[component]
fn EraserModes(settings: PaintSettings, on_change: EventHandler<PaintSettings>) -> Element {
    let translator = use_translator();
    let modes = [
        (EraserMode::Piece, "eraser-piece", "editor-paint-mode-piece"),
        (EraserMode::Item, "eraser-item", "editor-paint-mode-item"),
    ];
    rsx! {
        div { class: "style-bar__group",
            div {
                class: "segmented",
                role: "radiogroup",
                aria_label: translator.tr("editor-paint-mode"),
                for (mode, option, key) in modes {
                    Segment {
                        key: "{option}",
                        option,
                        label: translator.tr(key),
                        checked: settings.eraser_mode == mode,
                        on_pick: {
                            let settings = settings.clone();
                            move |()| on_change.call(PaintSettings { eraser_mode: mode, ..settings.clone() })
                        },
                    }
                }
            }
        }
    }
}

/// Uma opção de um `.segmented`.
#[component]
fn Segment(
    #[props(into)] option: String,
    label: String,
    checked: bool,
    on_pick: EventHandler<()>,
) -> Element {
    rsx! {
        button {
            class: "segmented__option",
            r#type: "button",
            role: "radio",
            "data-option": option,
            aria_checked: checked.to_string(),
            onclick: move |_| on_pick.call(()),
            "{label}"
        }
    }
}

#[cfg(test)]
mod tests;
