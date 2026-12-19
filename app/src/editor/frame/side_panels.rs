//! Painéis da direita da moldura: Camadas (`layers_panel.rs`), Iluminação do
//! mapa (`lighting_panel.rs`), Notas (`notes_panel.rs`) e, nas
//! ferramentas de objeto, Objetos (`objects_panel.rs`). O estilo da forma mora
//! na barra sobre o viewport (`style_bar.rs`).

use daidalos_core::document::{LayerId, LightingSettings};
use dioxus::prelude::*;

use super::layers_panel::{LayerRow, LayersPanel, LayersPanelEvent};
use super::lighting_panel::LightingPanel;
use super::notes_panel::{NoteRow, NotesPanel, NotesPanelEvent};
use super::objects_panel::{ObjectsPanel, ObjectsPanelEvent, ObjectsPanelState};

/// Coluna dos painéis: Camadas com `layers` (de cima para baixo), a ativa e a
/// opacidade dela (0–100). Sem `on_layer_event` (sem documento) o painel
/// Camadas não cria nada. A Iluminação do mapa aparece sempre que há
/// `lighting` (sem `on_lighting`, desabilitada). A seção Notas vem abaixo
/// quando há `notes` (o mapa tem camada de Notas). O painel Objetos aparece
/// abaixo quando há `objects` e `on_object_event`.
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
    #[props(default)] lighting: Option<LightingSettings>,
    #[props(default)] on_lighting: Option<EventHandler<LightingSettings>>,
    #[props(default)] notes: Option<Vec<NoteRow>>,
    #[props(default)] on_note_event: Option<EventHandler<NotesPanelEvent>>,
    #[props(default)] objects: Option<ObjectsPanelState>,
    #[props(default)] on_object_event: Option<EventHandler<ObjectsPanelEvent>>,
) -> Element {
    rsx! {
        aside { class: "side-panels",
            LayersPanel {
                layers,
                active: active_layer,
                opacity: layer_opacity,
                on_event: on_layer_event,
            }
            if let Some(settings) = lighting {
                LightingPanel {
                    settings,
                    disabled: on_lighting.is_none(),
                    on_change: move |next| {
                        if let Some(on_lighting) = on_lighting {
                            on_lighting.call(next);
                        }
                    },
                }
            }
            if let Some(rows) = notes {
                NotesPanel { rows, on_event: on_note_event }
            }
            if let (Some(state), Some(on_event)) = (objects, on_object_event) {
                ObjectsPanel { state, on_event }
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

    #[component]
    fn WithObjects() -> Element {
        rsx! { SidePanels { objects: ObjectsPanelState::default(), on_object_event: |_| {} } }
    }

    #[test]
    fn the_objects_panel_comes_below_layers_only_when_asked() {
        assert!(!render_empty().contains("objects-panel"));
        let mut dom = VirtualDom::new(WithObjects);
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let layers = html.find("Nenhuma camada.").expect("layers are drawn");
        let objects = html.find("objects-panel").expect("objects are drawn");
        assert!(layers < objects, "{html}");
    }

    #[test]
    fn the_column_has_no_grid_and_no_shape_style() {
        let html = render_empty();
        assert!(!html.contains("Grid"), "{html}");
        assert!(!html.contains("Próxima forma"), "{html}");
        assert!(!html.contains("Preenchimento"), "{html}");
    }
}
