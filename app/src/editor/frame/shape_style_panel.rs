//! O painel do estilo da forma: "Próxima forma" (o estilo que o próximo
//! traço recebe) e, na seleção, o das formas selecionadas. Preenchimento e
//! contorno pela paleta de 8 cores de mapa ou por `#rrggbb`; o contorno tem
//! interruptor e espessura em células. Cada mudança sai como [`StyleEdit`].

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{AreaFill, Color, LayerId, ShapeId, ShapeStroke, StrokeWidth};
use daidalos_core::geometry::ShapeGeometry;
use dioxus::prelude::*;

use crate::components::{FormMessage, FormMessageTone, PanelSection};
use crate::i18n::{MessageArg, use_translator};

/// As 8 cores de mapa da paleta, com a chave Fluent do nome de cada uma.
pub const MAP_PALETTE: [(Color, &str); 8] = [
    (Color::rgb(0x8a, 0x82, 0x73), "editor-color-stone"),
    (Color::rgb(0x5b, 0x56, 0x4d), "editor-color-dark-stone"),
    (Color::rgb(0x8b, 0x6a, 0x46), "editor-color-wood"),
    (Color::rgb(0x7a, 0x6a, 0x4f), "editor-color-earth"),
    (Color::rgb(0x6f, 0x7f, 0x4f), "editor-color-grass"),
    (Color::rgb(0x4f, 0x6f, 0x7a), "editor-color-water"),
    (Color::rgb(0xc9, 0xb4, 0x8a), "editor-color-sand"),
    (Color::rgb(0xa0, 0x50, 0x3a), "editor-color-brick"),
];

/// O estilo de uma forma: preenchimento, contorno (cor e espessura,
/// guardados mesmo desligado) e se o contorno está ligado. Padrão: Pedra, sem
/// contorno (`#5b564d`, 0,1 célula quando ligado).
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::ShapeStyle;
/// use daidalos_core::document::Color;
///
/// let style = ShapeStyle::default();
/// assert_eq!(style.fill, Color::rgb(0x8a, 0x82, 0x73));
/// assert_eq!(style.stroke(), None);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShapeStyle {
    /// A cor de preenchimento.
    pub fill: Color,
    /// A cor e a espessura do contorno.
    pub outline: ShapeStroke,
    /// O contorno está ligado.
    pub outline_on: bool,
}

impl Default for ShapeStyle {
    fn default() -> Self {
        Self {
            fill: MAP_PALETTE[0].0,
            outline: ShapeStroke {
                color: MAP_PALETTE[1].0,
                width: StrokeWidth::DEFAULT,
            },
            outline_on: false,
        }
    }
}

impl ShapeStyle {
    /// O contorno que vai para a forma: só ligado.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::frame::ShapeStyle;
    ///
    /// let style = ShapeStyle { outline_on: true, ..ShapeStyle::default() };
    /// assert_eq!(style.stroke().map(|stroke| stroke.width.get()), Some(0.1));
    /// ```
    #[must_use]
    pub const fn stroke(&self) -> Option<ShapeStroke> {
        if self.outline_on {
            Some(self.outline)
        } else {
            None
        }
    }

    /// A forma `geometry` com este estilo e o id `id`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::frame::ShapeStyle;
    /// use daidalos_core::document::ShapeId;
    /// use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
    /// use uuid::Uuid;
    ///
    /// let well = ShapeGeometry::ellipse(WorldPoint::new(5.0, 4.0)?, 1.5, 1.5)?;
    /// let fill = ShapeStyle::default().area_fill(ShapeId::from_uuid(Uuid::nil()), well);
    /// assert_eq!(fill.fill().to_hex(), "#8a8273");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn area_fill(&self, id: ShapeId, geometry: ShapeGeometry) -> AreaFill {
        AreaFill::new(id, geometry, self.fill, self.stroke())
    }

    /// O estilo de uma forma do documento (sem contorno, o contorno padrão
    /// desligado).
    fn of(shape: &AreaFill) -> Self {
        shape.stroke().map_or(
            Self {
                fill: shape.fill(),
                ..Self::default()
            },
            |outline| Self {
                fill: shape.fill(),
                outline,
                outline_on: true,
            },
        )
    }

    /// Este estilo com a mudança `edit`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::frame::{ShapeStyle, StyleEdit};
    ///
    /// let on = ShapeStyle::default().edited(StyleEdit::OutlineOn(true));
    /// assert!(on.stroke().is_some());
    /// ```
    #[must_use]
    pub const fn edited(self, edit: StyleEdit) -> Self {
        let outline = self.outline;
        match edit {
            StyleEdit::Fill(fill) => Self { fill, ..self },
            StyleEdit::OutlineColor(color) => Self {
                outline: ShapeStroke { color, ..outline },
                ..self
            },
            StyleEdit::OutlineOn(outline_on) => Self { outline_on, ..self },
            StyleEdit::OutlineWidth(width) => Self {
                outline: ShapeStroke { width, ..outline },
                ..self
            },
        }
    }
}

/// Uma mudança do painel do estilo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StyleEdit {
    /// A cor de preenchimento.
    Fill(Color),
    /// A cor do contorno.
    OutlineColor(Color),
    /// Liga ou desliga o contorno.
    OutlineOn(bool),
    /// A espessura do contorno.
    OutlineWidth(StrokeWidth),
}

impl StyleEdit {
    /// O comando que aplica a mudança às formas `ids` da camada `layer`,
    /// partindo do estilo mostrado `shown`: o preenchimento não mexe no
    /// contorno; mudar o contorno põe o contorno de `shown` editado em todas.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::frame::{ShapeStyle, StyleEdit};
    /// use daidalos_core::commands::EditCommand;
    /// use daidalos_core::document::{Color, LayerId};
    ///
    /// let edit = StyleEdit::Fill(Color::rgb(0x4f, 0x6f, 0x7a));
    /// let command = edit.command(ShapeStyle::default(), LayerId::FIRST, Vec::new());
    /// assert!(matches!(command, EditCommand::SetShapeStyle { stroke: None, .. }));
    /// ```
    #[must_use]
    pub const fn command(
        self,
        shown: ShapeStyle,
        layer: LayerId,
        ids: Vec<ShapeId>,
    ) -> EditCommand {
        let (fill, stroke) = match self {
            Self::Fill(fill) => (Some(fill), None),
            Self::OutlineColor(_) | Self::OutlineOn(_) | Self::OutlineWidth(_) => {
                (None, Some(shown.edited(self).stroke()))
            }
        };
        EditCommand::SetShapeStyle {
            layer,
            ids,
            fill,
            stroke,
        }
    }
}

/// Quais partes do estilo diferem entre as formas selecionadas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MixedStyle {
    /// Preenchimentos diferentes.
    pub fill: bool,
    /// Contornos diferentes (cor, espessura ou ligado).
    pub outline: bool,
}

/// As formas selecionadas da camada ativa: os ids, o estilo mostrado (o da
/// primeira, de baixo para cima) e o que difere entre elas.
#[derive(Debug, Clone, PartialEq)]
pub struct SelectedShapes {
    /// Os ids, na ordem de desenho.
    pub ids: Vec<ShapeId>,
    /// O estilo mostrado no painel.
    pub style: ShapeStyle,
    /// O que difere.
    pub mixed: MixedStyle,
}

impl SelectedShapes {
    /// As formas de `shapes` (uma camada) que estão em `selected`; nenhuma →
    /// `None`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::frame::SelectedShapes;
    ///
    /// assert_eq!(SelectedShapes::of(&[], &[]), None);
    /// ```
    #[must_use]
    pub fn of(shapes: &[AreaFill], selected: &[ShapeId]) -> Option<Self> {
        let chosen: Vec<&AreaFill> = shapes
            .iter()
            .filter(|shape| selected.contains(&shape.id()))
            .collect();
        let first = chosen.first()?;
        let mixed = MixedStyle {
            fill: chosen.iter().any(|shape| shape.fill() != first.fill()),
            outline: chosen.iter().any(|shape| shape.stroke() != first.stroke()),
        };
        Some(Self {
            ids: chosen.iter().map(|shape| shape.id()).collect(),
            style: ShapeStyle::of(first),
            mixed,
        })
    }
}

/// A espessura digitada ("0,25" ou "0.25") na faixa do [`StrokeWidth`].
fn parse_stroke_width(text: &str) -> Option<StrokeWidth> {
    let value: f32 = text.trim().replace(',', ".").parse().ok()?;
    StrokeWidth::new(value).ok()
}

/// O painel do estilo com o título `title` ("Próxima forma", "Seleção") e,
/// com `note`, a linha abaixo dele ("2 formas selecionadas"): preenchimento,
/// contorno com interruptor e, ligado, a espessura. A parte marcada em
/// `mixed` não mostra cor (nenhuma amostra pressionada, hex vazio com
/// "várias"). Cada mudança válida chama `on_change`.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::{ShapeStyle, ShapeStylePanel};
/// use daidalos_app::i18n::Translator;
/// use dioxus::prelude::*;
///
/// fn panel() -> Element {
///     rsx! { ShapeStylePanel { title: "Próxima forma", style: ShapeStyle::default(), on_change: |_| {} } }
/// }
/// # let mut dom = VirtualDom::new(panel);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("aria-label=\"Pedra\""));
/// ```
#[component]
pub fn ShapeStylePanel(
    #[props(into)] title: String,
    #[props(default)] note: Option<String>,
    style: ShapeStyle,
    #[props(default)] mixed: MixedStyle,
    on_change: EventHandler<StyleEdit>,
) -> Element {
    let translator = use_translator();
    rsx! {
        PanelSection { title,
            if let Some(note) = note {
                p { class: "selection-count", {note} }
            }
            ColorField {
                label: translator.tr("editor-shape-fill"),
                color: style.fill,
                mixed: mixed.fill,
                on_pick: move |fill| on_change.call(StyleEdit::Fill(fill)),
            }
            ColorField {
                label: translator.tr("editor-shape-stroke"),
                color: style.outline.color,
                mixed: mixed.outline,
                on_pick: move |color| on_change.call(StyleEdit::OutlineColor(color)),
                OutlineSwitch {
                    on: style.outline_on,
                    on_toggle: move |()| on_change.call(StyleEdit::OutlineOn(!style.outline_on)),
                }
            }
            if style.outline_on {
                StrokeWidthField {
                    width: style.outline.width,
                    on_pick: move |width| on_change.call(StyleEdit::OutlineWidth(width)),
                }
            }
        }
    }
}

/// O interruptor do contorno, no rótulo do campo.
#[component]
fn OutlineSwitch(on: bool, on_toggle: EventHandler<()>) -> Element {
    let translator = use_translator();
    let key = if on {
        "editor-shape-stroke-on"
    } else {
        "editor-shape-stroke-off"
    };
    rsx! {
        button {
            class: "fill-field__switch",
            r#type: "button",
            aria_pressed: on.to_string(),
            aria_label: translator.tr(key),
            onclick: move |_| on_toggle.call(()),
            span { class: "switch-indicator", "aria-hidden": "true", "data-on": on.to_string() }
        }
    }
}

/// Uma cor: rótulo (com `children` à direita, o interruptor), a paleta e o
/// campo `#rrggbb`. Hex inválido marca o campo e explica a forma; o campo
/// mostra o que foi digitado só enquanto não é uma cor (senão, a cor; com
/// `mixed`, vazio).
#[component]
fn ColorField(
    label: String,
    color: Color,
    mixed: bool,
    on_pick: EventHandler<Color>,
    children: Element,
) -> Element {
    let translator = use_translator();
    let hex = if mixed { String::new() } else { color.to_hex() };
    let mut typing = use_signal(|| None::<String>);
    let shown = typing().unwrap_or_else(|| hex.clone());
    let invalid = typing().is_some();
    let field_label = translator.tr_with(
        "editor-shape-hex",
        &[("field", MessageArg::from(label.as_str()))],
    );
    let preview = if mixed {
        String::new()
    } else {
        format!("background-color: {hex}")
    };
    rsx! {
        div { class: "fill-field",
            div { class: "fill-field__label", span { {label} } {children} }
            div { class: "swatch-row",
                for (swatch, key) in MAP_PALETTE {
                    button {
                        key: "{key}",
                        class: "swatch",
                        r#type: "button",
                        style: "background-color: {swatch.to_hex()}",
                        aria_label: translator.tr(key),
                        title: translator.tr(key),
                        aria_pressed: (!mixed && swatch == color).to_string(),
                        onclick: move |_| {
                            typing.set(None);
                            on_pick.call(swatch);
                        },
                    }
                }
            }
            div { class: "hex-input",
                span { class: "color-swatch", style: preview }
                input {
                    class: "text-input",
                    r#type: "text",
                    spellcheck: "false",
                    value: shown,
                    placeholder: if mixed { translator.tr("editor-shape-hex-mixed") },
                    aria_label: field_label,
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
                    // Enter, Backspace e Esc aqui são do campo, não do traço.
                    onkeydown: move |event: KeyboardEvent| event.stop_propagation(),
                }
            }
            if invalid {
                FormMessage { tone: FormMessageTone::Error, text: translator.tr("editor-shape-hex-invalid") }
            }
        }
    }
}

/// A espessura do contorno em células (0,05–1,00, passo 0,05); o valor fora
/// da faixa do [`StrokeWidth`] marca o campo.
#[component]
fn StrokeWidthField(width: StrokeWidth, on_pick: EventHandler<StrokeWidth>) -> Element {
    let translator = use_translator();
    let mut text = use_signal(|| format!("{:.2}", width.get()));
    let invalid = parse_stroke_width(&text.read()).is_none();
    let label = translator.tr("editor-shape-stroke-width");
    rsx! {
        div { class: "fill-field fill-field--width",
            span { class: "fill-field__label", {label.clone()} }
            input {
                class: "text-input",
                r#type: "number",
                min: "0.05",
                max: "1",
                step: "0.05",
                value: text(),
                aria_label: label,
                aria_invalid: invalid.to_string(),
                oninput: move |event: FormEvent| {
                    let typed = event.value();
                    if let Some(picked) = parse_stroke_width(&typed) {
                        on_pick.call(picked);
                    }
                    text.set(typed);
                },
                onkeydown: move |event: KeyboardEvent| event.stop_propagation(),
            }
        }
        if invalid {
            FormMessage { tone: FormMessageTone::Error, text: translator.tr("editor-shape-stroke-width-invalid") }
        }
    }
}

#[cfg(test)]
mod tests;
