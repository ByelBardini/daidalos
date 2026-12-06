//! Painéis da direita da moldura: Camadas (`layers_panel.rs`). O estilo da
//! forma mora na barra sobre o viewport (`style_bar.rs`).

use daidalos_core::document::LayerId;
use dioxus::prelude::*;

use super::layers_panel::{LayerRow, LayersPanel, LayersPanelEvent};

/// Coluna dos painéis: Camadas com `layers` (de cima para baixo), a ativa e a
/// opacidade dela (0–100). Sem `on_layer_event` (sem documento) o painel
/// Camadas não cria nada.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::SidePanels;
/// use daidalos_app::i18n::Translator;
/// use dioxus::prelude::*;
///
/// fn panels() -> Element {
///     rsx! { SidePanels {} }
/// }
/// # let mut dom = VirtualDom::new(panels);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Nenhuma camada."));
/// ```
#[component]
pub fn SidePanels(
    #[props(default)] layers: Vec<LayerRow>,
    #[props(default)] active_layer: Option<LayerId>,
    #[props(default)] layer_opacity: Option<u8>,
    #[props(default)] on_layer_event: Option<EventHandler<LayersPanelEvent>>,
) -> Element {
    rsx! {
        aside { class: "side-panels",
            LayersPanel {
                layers,
                active: active_layer,
                opacity: layer_opacity,
                on_event: on_layer_event,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Translator;

    fn render_empty() -> String {
        let mut dom = VirtualDom::new(|| rsx! { SidePanels {} });
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn without_a_document_the_layers_panel_is_empty_and_creates_nothing() {
        let html = render_empty();
        assert!(html.contains("Nenhuma camada."), "{html}");
        assert!(html.contains("Crie uma camada para desenhar."), "{html}");
        assert!(
            html.contains("aria-label=\"Nova camada\" disabled"),
            "{html}"
        );
    }

    #[test]
    fn the_column_has_no_grid_and_no_shape_style() {
        let html = render_empty();
        assert!(!html.contains("Grid"), "{html}");
        assert!(!html.contains("Próxima forma"), "{html}");
        assert!(!html.contains("Preenchimento"), "{html}");
    }
}
