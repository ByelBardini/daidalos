//! O estilo da próxima parede (espessura e pintura) e a barra "Próxima
//! parede" que o edita.

use daidalos_core::document::{Paint, Wall, WallError, WallId, WallThickness};
use daidalos_core::geometry::WorldPoint;
use dioxus::prelude::*;

use super::arrange_buttons::ArrangeButtons;
use super::shape_style::MAP_PALETTE;
use super::style_bar::{ColorSwatch, SwatchKeys};
use super::texture_tab::provide_texture_session;
use crate::editor::shape_actions::ArrangeAction;
use crate::i18n::use_translator;

/// As espessuras que a barra oferece, em células, com a chave Fluent do nome e
/// a altura em pixels do traço que as desenha no botão.
pub const WALL_PRESETS: [(f32, &str, u8); 4] = [
    (0.1, "editor-stroke-thin", 3),
    (0.2, "editor-stroke-medium", 5),
    (0.35, "editor-stroke-thick", 8),
    (0.5, "editor-stroke-heavy", 12),
];

const SWATCH_KEYS: SwatchKeys = SwatchKeys {
    color: "editor-wall-color",
    texture: "editor-wall-texture",
    picker: "editor-wall-picker",
};

/// O estilo de uma parede nova. Padrão: Média (0,2 célula) em Pedra escura.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::WallStyle;
///
/// assert_eq!(WallStyle::default().thickness.get(), 0.2);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct WallStyle {
    /// A espessura.
    pub thickness: WallThickness,
    /// A cor ou textura.
    pub paint: Paint,
}

/// Uma mudança da barra da parede.
#[derive(Debug, Clone, PartialEq)]
pub enum WallStyleEdit {
    /// Outra espessura.
    Thickness(WallThickness),
    /// Outra cor ou textura.
    Paint(Paint),
}

impl Default for WallStyle {
    fn default() -> Self {
        Self {
            thickness: WallThickness::DEFAULT,
            paint: Paint::Solid(MAP_PALETTE[1].0),
        }
    }
}

impl WallStyle {
    /// Este estilo com a mudança `edit`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::frame::{WallStyle, WallStyleEdit};
    /// use daidalos_core::document::WallThickness;
    ///
    /// let thick = WallStyleEdit::Thickness(WallThickness::new(0.5)?);
    /// assert_eq!(WallStyle::default().edited(thick).thickness.get(), 0.5);
    /// # Ok::<(), daidalos_core::document::WallThicknessError>(())
    /// ```
    #[must_use]
    pub fn edited(self, edit: WallStyleEdit) -> Self {
        match edit {
            WallStyleEdit::Thickness(thickness) => Self { thickness, ..self },
            WallStyleEdit::Paint(paint) => Self { paint, ..self },
        }
    }

    /// A parede sem aberturas por `points`, com este estilo.
    ///
    /// # Errors
    ///
    /// [`WallError`] quando o core recusa os pontos.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::frame::WallStyle;
    /// use daidalos_core::document::WallId;
    /// use uuid::Uuid;
    ///
    /// let id = WallId::from_uuid(Uuid::nil());
    /// assert!(WallStyle::default().wall(id, Vec::new(), false).is_err());
    /// ```
    pub fn wall(
        &self,
        id: WallId,
        points: Vec<WorldPoint>,
        closed: bool,
    ) -> Result<Wall, WallError> {
        let paint = self.paint.clone();
        Wall::new(id, points, closed, self.thickness, paint, Vec::new())
    }
}

/// A barra da parede: o título, as 4 espessuras, a amostra da pintura e, na
/// seleção, os espelhos e a ordem (`on_arrange`) e `group_button` (Agrupar ou
/// Desagrupar). Os cliques nela não chegam ao viewport.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::{WallStyle, WallStyleBar};
/// use daidalos_app::i18n::Translator;
/// use dioxus::prelude::*;
///
/// fn bar() -> Element {
///     rsx! { WallStyleBar { title: "Próxima parede", style: WallStyle::default(), on_change: |_| {} } }
/// }
/// # let mut dom = VirtualDom::new(bar);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Estilo da parede"));
/// ```
#[component]
pub fn WallStyleBar(
    #[props(into)] title: String,
    style: WallStyle,
    on_change: EventHandler<WallStyleEdit>,
    /// A seleção mistura espessuras: nenhuma marcada.
    #[props(default)]
    mixed_thickness: bool,
    /// A seleção mistura pinturas.
    #[props(default)]
    mixed_paint: bool,
    on_arrange: Option<EventHandler<ArrangeAction>>,
    group_button: Option<Element>,
) -> Element {
    let translator = use_translator();
    let mut open = use_signal(|| false);
    provide_texture_session();
    rsx! {
        div {
            class: "style-bar",
            role: "toolbar",
            aria_label: translator.tr("editor-wall-bar"),
            onmousedown: move |event| event.stop_propagation(),
            ondoubleclick: move |event| event.stop_propagation(),
            span { class: "style-bar__title", {title} }
            span { class: "style-bar__divider" }
            div { class: "style-bar__group",
                span { class: "style-bar__label", {translator.tr("editor-wall-thickness")} }
                WallThicknesses {
                    current: (!mixed_thickness).then_some(style.thickness),
                    on_change,
                }
            }
            span { class: "style-bar__divider" }
            div { class: "style-bar__group",
                span { class: "style-bar__label", {translator.tr("editor-wall-color-label")} }
                ColorSwatch {
                    keys: SWATCH_KEYS,
                    paint: style.paint.clone(),
                    known: vec![style.paint.clone()],
                    mixed: mixed_paint,
                    expanded: open(),
                    on_open: move |next| open.set(next),
                    on_paint: move |paint| on_change.call(WallStyleEdit::Paint(paint)),
                }
            }
            if let Some(on_arrange) = on_arrange {
                ArrangeButtons { on_arrange }
            }
            {group_button}
        }
    }
}

#[component]
fn WallThicknesses(
    current: Option<WallThickness>,
    on_change: EventHandler<WallStyleEdit>,
) -> Element {
    let translator = use_translator();
    rsx! {
        div {
            class: "stroke-widths",
            role: "radiogroup",
            aria_label: translator.tr("editor-wall-thickness-group"),
            for (cells, key, pixels) in WALL_PRESETS {
                button {
                    key: "{key}",
                    class: "stroke-widths__option",
                    r#type: "button",
                    role: "radio",
                    aria_checked: current
                        .is_some_and(|now| (now.get() - cells).abs() < f32::EPSILON)
                        .to_string(),
                    aria_label: translator.tr(key),
                    title: translator.tr(key),
                    onclick: move |_| match WallThickness::new(cells) {
                        Ok(thickness) => on_change.call(WallStyleEdit::Thickness(thickness)),
                        Err(error) => tracing::warn!(%error, "wall preset out of range"),
                    },
                    span { class: "stroke-widths__line", style: "height: {pixels}px" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
