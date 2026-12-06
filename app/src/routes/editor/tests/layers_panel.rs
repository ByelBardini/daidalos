//! O painel Camadas na moldura: cada evento vira comando do histórico.

use std::sync::Arc;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{Layer, LayerId, LayerName};
use dioxus::html::Modifiers;
use uuid::Uuid;

use super::map_editing::{frame_after, press};
use crate::routes::library::fixtures::dom_events::{mount, mouse};
use crate::services::IdSource;
use crate::test_support::SequentialIdSource;

fn row_of(html: &str, name: &str) -> Option<usize> {
    html.find(&format!("title=\"{name}\">{name}</span>"))
}

/// "Teto" no topo; a ativa segue "Chão", embaixo.
fn ceiling_over_the_floor() -> EditCommand {
    let name = LayerName::new("Teto").expect("valid name");
    let layer = Layer::floor(LayerId::from_uuid(Uuid::from_u128(50)), name);
    EditCommand::AddLayer { layer, index: 1 }
}

#[test]
fn create_adds_camada_2_above_the_active_and_ctrl_z_takes_it_out() {
    let mut dom = frame_after(vec![ceiling_over_the_floor()]);
    let ids: Arc<dyn IdSource> = Arc::new(SequentialIdSource::default());
    dom.provide_root_context(ids);
    let listeners = mount(&mut dom);
    mouse(
        &dom,
        "click",
        listeners.with_attr("aria-label", "Nova camada"),
    );
    dom.render_immediate_to_vec();
    let html = dioxus_ssr::render(&dom);
    let ceiling = row_of(&html, "Teto");
    let (new, floor) = (row_of(&html, "Camada 2"), row_of(&html, "Chão"));
    assert!(ceiling.is_some() && ceiling < new && new < floor, "{html}");
    assert!(
    html.contains("layer-row--active\" aria-current=\"true\" draggable=\"true\"><span class=\"layer-row__grip\" title=\"Arraste para reordenar\">")
        && html.contains("aria-label=\"Apagar a camada “Camada 2”\""),
    "{html}"
);

    let frame = listeners.of("keydown")[0];
    press(&mut dom, frame, "z", Modifiers::CONTROL);
    let html = dioxus_ssr::render(&dom);
    assert_eq!(row_of(&html, "Camada 2"), None, "{html}");
    assert!(row_of(&html, "Chão").is_some(), "{html}");
}

#[test]
fn hiding_the_active_layer_goes_through_the_history() {
    let mut dom = frame_after(Vec::new());
    let listeners = mount(&mut dom);
    mouse(
        &dom,
        "click",
        listeners.with_attr("aria-label", "Ocultar “Chão”"),
    );
    dom.render_immediate_to_vec();
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("aria-label=\"Mostrar “Chão”\""), "{html}");
    assert!(html.contains("está oculta"), "{html}");

    press(
        &mut dom,
        listeners.of("keydown")[0],
        "z",
        Modifiers::CONTROL,
    );
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("aria-label=\"Ocultar “Chão”\""), "{html}");
}

#[test]
fn create_without_an_id_source_changes_nothing() {
    let mut dom = frame_after(Vec::new());
    let listeners = mount(&mut dom);
    mouse(
        &dom,
        "click",
        listeners.with_attr("aria-label", "Nova camada"),
    );
    dom.render_immediate_to_vec();
    assert_eq!(row_of(&dioxus_ssr::render(&dom), "Camada 2"), None);
}
