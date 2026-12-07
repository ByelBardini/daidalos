//! A barra de estilo que flutua no topo do viewport com uma forma escolhida
//! ou uma seleção: o título (só na seleção), o preenchimento (interruptor e,
//! ligado, a amostra) e o contorno (interruptor e, ligado, a amostra e as 4
//! espessuras). A amostra abre o [`ColorPopover`] logo abaixo dela.

use daidalos_core::document::{Color, Paint, StrokeWidth, TextureRef};
use dioxus::prelude::*;

use super::color_popover::ColorPopover;
use super::shape_style::{MixedStyle, STROKE_PRESETS, ShapeStyle, StyleEdit};
use super::texture_tab::{paint_background, provide_texture_session, use_missing_upload};
use crate::i18n::{MessageArg, Translator, use_translator};
use crate::services::TexturePack;

/// A parte do estilo que uma amostra pinta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StylePart {
    Fill,
    Outline,
}

impl StylePart {
    const fn name_key(self) -> &'static str {
        match self {
            Self::Fill => "editor-shape-fill",
            Self::Outline => "editor-shape-stroke",
        }
    }

    const fn swatch_key(self) -> &'static str {
        match self {
            Self::Fill => "editor-shape-fill-color",
            Self::Outline => "editor-shape-stroke-color",
        }
    }

    const fn texture_key(self) -> &'static str {
        match self {
            Self::Fill => "editor-shape-fill-texture",
            Self::Outline => "editor-shape-stroke-texture",
        }
    }

    const fn picker_key(self) -> &'static str {
        match self {
            Self::Fill => "editor-shape-fill-picker",
            Self::Outline => "editor-shape-stroke-picker",
        }
    }

    fn color_edit(self, color: Color) -> StyleEdit {
        self.paint_edit(Paint::Solid(color))
    }

    const fn paint_edit(self, paint: Paint) -> StyleEdit {
        match self {
            Self::Fill => StyleEdit::Fill(paint),
            Self::Outline => StyleEdit::OutlineColor(paint),
        }
    }

    const fn switch_edit(self, on: bool) -> StyleEdit {
        match self {
            Self::Fill => StyleEdit::FillOn(on),
            Self::Outline => StyleEdit::OutlineOn(on),
        }
    }
}

/// A barra com o estilo `style` e, com `title`, o título à esquerda ("2
/// formas selecionadas"). A parte desligada mostra só o interruptor; a
/// marcada em `mixed` mostra a amostra listrada e nenhuma espessura marcada.
/// Cada mudança chama `on_change`; os cliques na barra não chegam ao
/// viewport.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::{ShapeStyle, StyleBar};
/// use daidalos_app::i18n::Translator;
/// use dioxus::prelude::*;
///
/// fn bar() -> Element {
///     rsx! { StyleBar { style: ShapeStyle::default(), on_change: |_| {} } }
/// }
/// # let mut dom = VirtualDom::new(bar);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("role=\"toolbar\""));
/// ```
#[component]
pub fn StyleBar(
    #[props(default, into)] title: Option<String>,
    style: ShapeStyle,
    #[props(default)] mixed: MixedStyle,
    on_change: EventHandler<StyleEdit>,
) -> Element {
    let translator = use_translator();
    let open = use_signal(|| None::<StylePart>);
    provide_texture_session();
    let known = vec![style.fill.clone(), style.outline.paint.clone()];
    rsx! {
        div {
            class: "style-bar",
            role: "toolbar",
            aria_label: translator.tr("editor-style-bar"),
            // O mousedown aqui não pode começar um traço ou uma seleção.
            onmousedown: move |event| event.stop_propagation(),
            ondoubleclick: move |event| event.stop_propagation(),
            if let Some(title) = title {
                span { class: "style-bar__title", {title} }
                span { class: "style-bar__divider" }
            }
            div { class: "style-bar__group",
                PartSwitch { part: StylePart::Fill, on: style.fill_on, open, on_change }
                if style.fill_on {
                    ColorSwatch { part: StylePart::Fill, paint: style.fill.clone(), known: known.clone(), mixed: mixed.fill, open, on_change }
                }
            }
            span { class: "style-bar__divider" }
            div { class: "style-bar__group",
                PartSwitch { part: StylePart::Outline, on: style.outline_on, open, on_change }
                if style.outline_on {
                    ColorSwatch { part: StylePart::Outline, paint: style.outline.paint.clone(), known, mixed: mixed.outline, open, on_change }
                    StrokeWidths { style, mixed: mixed.outline, on_change }
                }
            }
        }
    }
}

/// O interruptor da parte, com o nome dela ao lado; trocar fecha o seletor
/// aberto (desligada, a amostra some).
#[component]
fn PartSwitch(
    part: StylePart,
    on: bool,
    open: Signal<Option<StylePart>>,
    on_change: EventHandler<StyleEdit>,
) -> Element {
    let mut open = open;
    let translator = use_translator();
    let name = translator.tr(part.name_key());
    rsx! {
        button {
            class: "style-switch",
            r#type: "button",
            role: "switch",
            aria_checked: on.to_string(),
            aria_label: "{name}",
            onclick: move |_| {
                open.set(None);
                on_change.call(part.switch_edit(!on));
            },
            span { class: "style-switch__track", "aria-hidden": "true" }
            span { class: "style-switch__name", "{name}" }
        }
    }
}

/// A amostra da cor da parte; aberta, o seletor fica embaixo dela.
#[component]
fn ColorSwatch(
    part: StylePart,
    paint: Paint,
    known: Vec<Paint>,
    mixed: bool,
    open: Signal<Option<StylePart>>,
    on_change: EventHandler<StyleEdit>,
) -> Element {
    let translator = use_translator();
    let mut open = open;
    let expanded = open() == Some(part);
    let missing = use_missing_upload((!mixed).then_some(&paint)).is_some();
    let label = swatch_label(&translator, part, &paint, mixed);
    rsx! {
        span { class: "style-bar__color",
            button {
                class: swatch_class(mixed, missing),
                r#type: "button",
                style: if mixed { String::new() } else { paint_background(&paint) },
                aria_label: label,
                aria_haspopup: "dialog",
                aria_expanded: expanded.to_string(),
                onclick: move |_| open.set(if expanded { None } else { Some(part) }),
            }
            if expanded {
                ColorPopover {
                    label: translator.tr(part.picker_key()),
                    color: paint.fallback_color(),
                    mixed,
                    paint: Some(paint.clone()),
                    known,
                    on_paint: move |picked| on_change.call(part.paint_edit(picked)),
                    on_pick: move |picked| on_change.call(part.color_edit(picked)),
                    on_close: move |()| open.set(None),
                }
            }
        }
    }
}

const fn swatch_class(mixed: bool, missing: bool) -> &'static str {
    match (mixed, missing) {
        (true, _) => "style-swatch style-swatch--mixed",
        (false, true) => "style-swatch style-swatch--missing",
        (false, false) => "style-swatch",
    }
}

/// "Cor do preenchimento: #8a8273" ou, numa textura, "Textura do
/// preenchimento: Pedra lisa".
fn swatch_label(translator: &Translator, part: StylePart, paint: &Paint, mixed: bool) -> String {
    if mixed {
        let hex = translator.tr("editor-shape-color-mixed");
        return translator.tr_with(part.swatch_key(), &[("hex", MessageArg::from(hex))]);
    }
    match paint {
        Paint::Solid(color) => translator.tr_with(
            part.swatch_key(),
            &[("hex", MessageArg::from(color.to_hex()))],
        ),
        Paint::Texture { texture, .. } => translator.tr_with(
            part.texture_key(),
            &[("name", MessageArg::from(texture_name(translator, texture)))],
        ),
    }
}

fn texture_name(translator: &Translator, texture: &TextureRef) -> String {
    let in_pack = match texture {
        TextureRef::Builtin { id } => TexturePack::find_id(id),
        TextureRef::Upload { .. } => None,
    };
    translator.tr(in_pack.map_or("texture-upload-unnamed", |found| found.name_key))
}

/// As 4 espessuras do contorno, cada uma desenhada como um traço; marcada a
/// do contorno (nenhuma com contornos diferentes).
#[component]
fn StrokeWidths(style: ShapeStyle, mixed: bool, on_change: EventHandler<StyleEdit>) -> Element {
    let translator = use_translator();
    let current = (style.outline_on && !mixed).then_some(style.outline.width.get());
    rsx! {
        div {
            class: "stroke-widths",
            role: "radiogroup",
            aria_label: translator.tr("editor-shape-stroke-width"),
            for (cells, key, pixels) in STROKE_PRESETS {
                button {
                    key: "{key}",
                    class: "stroke-widths__option",
                    r#type: "button",
                    role: "radio",
                    aria_checked: (current == Some(cells)).to_string(),
                    aria_label: translator.tr(key),
                    title: translator.tr(key),
                    onclick: move |_| match StrokeWidth::new(cells) {
                        Ok(width) => on_change.call(StyleEdit::OutlineWidth(width)),
                        Err(error) => tracing::warn!(%error, "stroke preset out of range"),
                    },
                    span { class: "stroke-widths__line", style: "height: {pixels}px" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
