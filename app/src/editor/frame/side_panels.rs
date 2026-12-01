//! Painéis da direita da moldura: Camadas (vazio, sem documento) e Grid (os
//! valores padrão do core, só leitura).

use daidalos_core::document::{GridLineStyle, GridSettings};
use dioxus::prelude::*;

use crate::components::{IconButton, IconButtonSize, IconName, PanelSection};
use crate::i18n::{MessageArg, Translator, use_translator};

/// Coluna dos painéis com o grid recebido (`GridSettings::default()` enquanto
/// não há documento).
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
/// # assert!(dioxus_ssr::render(&dom).contains("Nenhuma camada ainda."));
/// ```
#[component]
pub fn SidePanels(grid: GridSettings) -> Element {
    rsx! {
        aside { class: "side-panels",
            LayersPanel {}
            GridPanel { grid }
        }
    }
}

#[component]
fn LayersPanel() -> Element {
    let translator = use_translator();
    rsx! {
        PanelSection {
            title: translator.tr("editor-panel-layers"),
            action: rsx! {
                IconButton {
                    icon: IconName::Plus,
                    aria_label: translator.tr("editor-layers-new"),
                    disabled: true,
                    size: IconButtonSize::Small,
                }
            },
            p { class: "panel-empty", {translator.tr("editor-layers-empty")} }
            p { class: "panel-empty panel-empty--detail", {translator.tr("editor-layers-empty-detail")} }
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
    use daidalos_core::document::{MAP_BACKGROUND_DEFAULT, Opacity};

    fn render_panels(grid: GridSettings) -> String {
        let mut dom = VirtualDom::new_with_props(SidePanels, SidePanelsProps { grid });
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn row(label: &str, value: &str) -> String {
        format!("<dt>{label}</dt><dd class=\"mono\">{value}</dd>")
    }

    #[test]
    fn layers_panel_is_empty_with_new_layer_disabled() {
        let html = render_panels(GridSettings::default());
        assert!(html.contains("Nenhuma camada ainda."), "{html}");
        assert!(
            html.contains("Criar camadas chega com o documento do mapa."),
            "{html}"
        );
        assert!(
            html.contains("aria-label=\"Nova camada (na fase 1)\" disabled"),
            "{html}"
        );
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
