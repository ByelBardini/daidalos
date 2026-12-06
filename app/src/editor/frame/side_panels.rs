//! Painéis da direita da moldura: Camadas (`layers_panel.rs`), Seleção ou
//! Próxima forma (`shape_style_panel.rs`) e Grid (os valores padrão do core,
//! só leitura).

use daidalos_core::document::{GridLineStyle, GridSettings, LayerId};
use dioxus::prelude::*;

use super::layers_panel::{LayerRow, LayersPanel, LayersPanelEvent};
use super::shape_style_panel::{SelectedShapes, ShapeStyle, ShapeStylePanel, StyleEdit};
use crate::components::PanelSection;
use crate::i18n::{MessageArg, Translator, use_translator};

/// Coluna dos painéis: Camadas com `layers` (de cima para baixo), a ativa e a
/// opacidade dela (0–100), "Seleção" com o estilo de `selection` (só com
/// `on_selection_style`) ou, sem seleção, "Próxima forma" com `next_shape` (só
/// quando há `on_next_shape`, isto é, documento) e o grid recebido
/// (`GridSettings::default()` enquanto não há documento). Sem
/// `on_layer_event` (sem documento) o painel Camadas não cria nada.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::SidePanels;
/// use daidalos_app::i18n::Translator;
/// use daidalos_core::document::GridSettings;
/// use dioxus::prelude::*;
///
/// fn panels() -> Element {
///     rsx! { SidePanels { grid: GridSettings::default() } }
/// }
/// # let mut dom = VirtualDom::new(panels);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Nenhuma camada."));
/// ```
#[component]
pub fn SidePanels(
    grid: GridSettings,
    #[props(default)] layers: Vec<LayerRow>,
    #[props(default)] active_layer: Option<LayerId>,
    #[props(default)] layer_opacity: Option<u8>,
    #[props(default)] on_layer_event: Option<EventHandler<LayersPanelEvent>>,
    #[props(default)] next_shape: ShapeStyle,
    #[props(default)] on_next_shape: Option<EventHandler<ShapeStyle>>,
    #[props(default)] selection: Option<SelectedShapes>,
    #[props(default)] on_selection_style: Option<EventHandler<StyleEdit>>,
) -> Element {
    let translator = use_translator();
    let selected = selection.zip(on_selection_style);
    rsx! {
        aside { class: "side-panels",
            LayersPanel {
                layers,
                active: active_layer,
                opacity: layer_opacity,
                on_event: on_layer_event,
            }
            if let Some((selection, on_change)) = selected {
                SelectionPanel { selection, on_change }
            } else if let Some(on_next) = on_next_shape {
                ShapeStylePanel {
                    title: translator.tr("editor-next-shape"),
                    style: next_shape,
                    on_change: move |edit| on_next.call(next_shape.edited(edit)),
                }
            }
            GridPanel { grid }
        }
    }
}

/// O painel "Seleção": quantas formas e o estilo delas. A chave (os ids)
/// remonta o painel quando a seleção muda, porque o campo da espessura guarda
/// o texto digitado.
#[component]
fn SelectionPanel(selection: SelectedShapes, on_change: EventHandler<StyleEdit>) -> Element {
    let translator = use_translator();
    let count = u32::try_from(selection.ids.len()).unwrap_or(u32::MAX);
    let note = translator.tr_with(
        "editor-selection-count",
        &[("count", MessageArg::from(count))],
    );
    let key: String = selection.ids.iter().map(ToString::to_string).collect();
    rsx! {
        for key in std::iter::once(key) {
            ShapeStylePanel {
                key: "{key}",
                title: translator.tr("editor-selection"),
                note: note.clone(),
                style: selection.style,
                mixed: selection.mixed,
                on_change,
            }
        }
    }
}

#[component]
fn GridPanel(grid: GridSettings) -> Element {
    let translator = use_translator();
    let hex = grid.color.to_hex();
    rsx! {
        PanelSection { title: translator.tr("editor-panel-grid"),
            dl { class: "property-list",
                PropertyRow { label: translator.tr("editor-grid-visible"),
                    span {
                        class: "switch-indicator",
                        role: "img",
                        aria_label: translator.tr(visibility_key(grid.visible)),
                        "data-on": grid.visible.to_string(),
                    }
                }
                PropertyRow { label: translator.tr("editor-grid-color"),
                    span { class: "color-swatch", style: "background-color: {hex}" }
                    "{hex}"
                }
                PropertyRow { label: translator.tr("editor-grid-opacity"), {opacity_text(&translator, grid)} }
                PropertyRow { label: translator.tr("editor-grid-thickness"), {thickness_text(&translator, grid)} }
                PropertyRow { label: translator.tr("editor-grid-style"), {translator.tr(style_key(grid.style))} }
            }
            p { class: "panel-note", {translator.tr("editor-grid-read-only")} }
        }
    }
}

/// Uma linha rótulo → valor do painel; o valor sai em mono.
#[component]
fn PropertyRow(label: String, children: Element) -> Element {
    rsx! {
        div { class: "property-list__row",
            dt { {label} }
            dd { class: "mono", {children} }
        }
    }
}

const fn visibility_key(visible: bool) -> &'static str {
    if visible {
        "editor-grid-on"
    } else {
        "editor-grid-off"
    }
}

const fn style_key(style: GridLineStyle) -> &'static str {
    match style {
        GridLineStyle::Line => "editor-grid-style-line",
        GridLineStyle::Dotted => "editor-grid-style-dotted",
    }
}

/// "25 %": a opacidade `0.0..=1.0` em porcentagem inteira.
fn opacity_text(translator: &Translator, grid: GridSettings) -> String {
    let percent = (grid.opacity.get() * 100.0).round();
    translator.tr_with(
        "editor-grid-opacity-value",
        &[("percent", MessageArg::from(percent))],
    )
}

/// "0,02 célula".
fn thickness_text(translator: &Translator, grid: GridSettings) -> String {
    let cells = MessageArg::from(grid.thickness.get());
    translator.tr_with("editor-grid-thickness-value", &[("cells", cells)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::frame::MixedStyle;
    use daidalos_core::document::{MAP_BACKGROUND_DEFAULT, Opacity, ShapeId};

    /// O painel sem documento, como a moldura abrindo o mapa.
    #[component]
    fn GridOnly(grid: GridSettings) -> Element {
        rsx! { SidePanels { grid } }
    }

    fn render_panels(grid: GridSettings) -> String {
        let mut dom = VirtualDom::new_with_props(GridOnly, GridOnlyProps { grid });
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn row(label: &str, value: &str) -> String {
        format!("<dt>{label}</dt><dd class=\"mono\">{value}</dd>")
    }

    #[test]
    fn without_a_document_the_layers_panel_is_empty_and_creates_nothing() {
        let html = render_panels(GridSettings::default());
        assert!(html.contains("Nenhuma camada."), "{html}");
        assert!(html.contains("Crie uma camada para desenhar."), "{html}");
        assert!(
            html.contains("aria-label=\"Nova camada\" disabled"),
            "{html}"
        );
        assert!(!html.contains("Próxima forma"), "{html}");
    }

    /// O painel com duas formas selecionadas de estilos diferentes.
    #[component]
    fn TwoSelected(selection: SelectedShapes) -> Element {
        rsx! {
            SidePanels {
                grid: GridSettings::default(),
                on_next_shape: |_| {},
                selection,
                on_selection_style: |_| {},
            }
        }
    }

    #[test]
    fn two_shapes_of_different_styles_show_the_count_and_no_color() {
        let id = |n| ShapeId::from_uuid(uuid::Uuid::from_u128(n));
        let style = ShapeStyle::default();
        let selection = SelectedShapes {
            ids: vec![id(1), id(2)],
            style,
            mixed: MixedStyle {
                fill: true,
                outline: true,
            },
        };
        let mut dom = VirtualDom::new_with_props(TwoSelected, TwoSelectedProps { selection });
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("<span>Seleção</span>"), "{html}");
        assert!(
            html.contains("<p class=\"selection-count\">2 formas selecionadas</p>"),
            "{html}"
        );
        assert!(!html.contains("aria-pressed=\"true\""), "{html}");
        assert_eq!(
            html.matches("value=\"\" placeholder=\"várias\"").count(),
            2,
            "{html}"
        );
        assert!(!html.contains("Próxima forma"), "{html}");
    }

    #[test]
    fn grid_panel_formats_the_default_grid() {
        let html = render_panels(GridSettings::default());
        assert!(html.contains(&row("Opacidade", "25 %")), "{html}");
        assert!(html.contains(&row("Espessura", "0,02 célula")), "{html}");
        assert!(html.contains(&row("Estilo", "Linha")), "{html}");
        assert!(html.contains("aria-label=\"Ligado\""), "{html}");
        assert!(html.contains("Valores padrão do grid."), "{html}");
    }

    #[test]
    fn grid_panel_shows_the_color_as_hex_with_a_swatch() {
        let grid = GridSettings::default();
        let hex = grid.color.to_hex();
        let html = render_panels(grid);
        assert!(
            html.contains(&format!("style=\"background-color: {hex}\"></span>{hex}")),
            "{html}"
        );
    }

    #[test]
    fn grid_panel_follows_the_settings_it_receives() {
        let grid = GridSettings {
            // Qualquer cor que não seja o preto padrão serve.
            color: MAP_BACKGROUND_DEFAULT,
            opacity: Opacity::new(0.07).expect("0.07 is in range"),
            style: GridLineStyle::Dotted,
            visible: false,
            ..GridSettings::default()
        };
        let html = render_panels(grid);
        assert!(html.contains(&row("Opacidade", "7 %")), "{html}");
        assert!(html.contains(&row("Estilo", "Pontilhado")), "{html}");
        assert!(html.contains("aria-label=\"Desligado\""), "{html}");
        assert!(html.contains(&grid.color.to_hex()), "{html}");
    }
}
