//! O painel Camadas na moldura: cada evento vira comando do histórico.

use std::sync::Arc;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{Layer, LayerId, LayerName};
use dioxus::html::Modifiers;
use uuid::Uuid;

use dioxus::prelude::{Key, VirtualDom};

use super::super::blocked_hint;
use super::map_editing::{frame_after, press};
use crate::editor::map_editing::{LayerBlock, LayerKind};
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{Listeners, mount, mouse, press_with, rerender};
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

/// Clica no "+" e escolhe a `down`-ésima linha do menu de tipo (0 = Chão).
fn create_kind(dom: &mut VirtualDom, listeners: &Listeners, down: usize) {
    mouse(
        dom,
        "click",
        listeners.with_attr("aria-label", "Nova camada"),
    );
    let menu = rerender(dom).with_attr("aria-label", "Tipo da nova camada");
    for _ in 0..down {
        press_with(dom, menu, Key::ArrowDown, Modifiers::empty());
    }
    press_with(dom, menu, Key::Enter, Modifiers::empty());
    dom.render_immediate_to_vec();
}

#[test]
fn create_adds_camada_2_above_the_active_and_ctrl_z_takes_it_out() {
    let mut dom = frame_after(vec![ceiling_over_the_floor()]);
    let ids: Arc<dyn IdSource> = Arc::new(SequentialIdSource::default());
    dom.provide_root_context(ids);
    let listeners = mount(&mut dom);
    create_kind(&mut dom, &listeners, 0);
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
    create_kind(&mut dom, &listeners, 0);
    assert_eq!(row_of(&dioxus_ssr::render(&dom), "Camada 2"), None);
}

#[test]
fn create_walls_adds_paredes_2_as_a_walls_layer_and_ctrl_z_takes_it_out() {
    let mut dom = frame_after(Vec::new());
    let ids: Arc<dyn IdSource> = Arc::new(SequentialIdSource::default());
    dom.provide_root_context(ids);
    let listeners = mount(&mut dom);
    create_kind(&mut dom, &listeners, 1);
    let html = dioxus_ssr::render(&dom);
    assert!(row_of(&html, "Paredes 2").is_some(), "{html}");
    assert!(
        html.contains("aria-label=\"Apagar a camada “Paredes 2”\""),
        "{html}"
    );
    press(
        &mut dom,
        listeners.of("keydown")[0],
        "z",
        Modifiers::CONTROL,
    );
    assert_eq!(row_of(&dioxus_ssr::render(&dom), "Paredes 2"), None);
}

#[test]
fn create_objects_adds_objetos_2_as_an_objects_layer_and_ctrl_z_takes_it_out() {
    let mut dom = frame_after(Vec::new());
    let ids: Arc<dyn IdSource> = Arc::new(SequentialIdSource::default());
    dom.provide_root_context(ids);
    let listeners = mount(&mut dom);
    create_kind(&mut dom, &listeners, 2);
    let html = dioxus_ssr::render(&dom);
    let row = html
        .split("<li ")
        .find(|piece| piece.contains("title=\"Objetos 2\""))
        .expect("the new row");
    assert!(row.contains(">Objetos</span>"), "{html}");
    press(
        &mut dom,
        listeners.of("keydown")[0],
        "z",
        Modifiers::CONTROL,
    );
    assert_eq!(row_of(&dioxus_ssr::render(&dom), "Objetos 2"), None);
}

#[test]
fn create_notes_adds_notas_2_as_a_notes_layer_and_ctrl_z_takes_it_out() {
    let mut dom = frame_after(Vec::new());
    let ids: Arc<dyn IdSource> = Arc::new(SequentialIdSource::default());
    dom.provide_root_context(ids);
    let listeners = mount(&mut dom);
    create_kind(&mut dom, &listeners, 4);
    let html = dioxus_ssr::render(&dom);
    let row = html
        .split("<li ")
        .find(|piece| piece.contains("title=\"Notas 2\""))
        .expect("the new row");
    assert!(row.contains(">Só do mestre</span>"), "{html}");
    press(
        &mut dom,
        listeners.of("keydown")[0],
        "z",
        Modifiers::CONTROL,
    );
    assert_eq!(row_of(&dioxus_ssr::render(&dom), "Notas 2"), None);
}

#[test]
fn rectangle_is_disabled_on_the_notes_layer_and_the_footer_says_why() {
    let mut dom = frame_after(Vec::new());
    let listeners = mount(&mut dom);
    mouse(&dom, "click", listeners.with_attr("title", "Notas"));
    dom.render_immediate_to_vec();
    press(
        &mut dom,
        listeners.of("keydown")[0],
        "r",
        Modifiers::empty(),
    );
    let html = dioxus_ssr::render(&dom);
    assert!(
        button_of(&html, "Retângulo (R)").contains(" disabled"),
        "{html}"
    );
    assert!(
        html.contains(
            "Pintura e formas só vão numa camada de chão. Escolha uma camada de chão ou crie uma com o +."
        ),
        "{html}"
    );
}

#[test]
fn the_notes_block_says_notes_only_go_on_a_notes_layer() {
    let translator = Translator::pt_br().expect("the embedded pt-BR files load");
    let block = LayerBlock::WrongKind {
        name: LayerName::new("Chão").expect("valid name"),
        needs: LayerKind::Notes,
    };
    assert_eq!(
        blocked_hint(&translator, &block),
        "Notas só vão numa camada de notas. Escolha uma camada de notas ou crie uma com o +."
    );
}

#[test]
fn the_objects_block_says_objects_only_go_on_an_objects_layer() {
    let translator = Translator::pt_br().expect("the embedded pt-BR files load");
    let block = LayerBlock::WrongKind {
        name: LayerName::new("Chão").expect("valid name"),
        needs: LayerKind::Objects,
    };
    assert_eq!(
        blocked_hint(&translator, &block),
        "Objetos só vão numa camada de objetos. Ative uma ou crie com o + em Camadas."
    );
}

#[test]
fn walls_tools_are_disabled_on_the_floor_and_the_footer_says_why() {
    let mut dom = frame_after(Vec::new());
    let listeners = mount(&mut dom);
    press(
        &mut dom,
        listeners.of("keydown")[0],
        "w",
        Modifiers::empty(),
    );
    let html = dioxus_ssr::render(&dom);
    for label in ["Parede (W)", "Porta/Janela (D)"] {
        assert!(
            button_of(&html, label).contains(" disabled"),
            "{label}: {html}"
        );
    }
    assert!(
        !button_of(&html, "Retângulo (R)").contains(" disabled"),
        "{html}"
    );
    assert!(
        html.contains(
            "Paredes só vão numa camada de paredes. Escolha a camada Paredes ou crie uma com o +."
        ),
        "{html}"
    );
}

#[test]
fn shape_tools_are_disabled_on_the_walls_layer_and_walls_tools_are_free() {
    let mut dom = frame_after(Vec::new());
    let listeners = mount(&mut dom);
    mouse(&dom, "click", listeners.with_attr("title", "Paredes"));
    dom.render_immediate_to_vec();
    let html = dioxus_ssr::render(&dom);
    for label in ["Retângulo (R)", "Elipse (L)", "Polígono (P)"] {
        assert!(
            button_of(&html, label).contains(" disabled"),
            "{label}: {html}"
        );
    }
    for label in ["Parede (W)", "Porta/Janela (D)"] {
        assert!(
            !button_of(&html, label).contains(" disabled"),
            "{label}: {html}"
        );
    }
}

fn button_of<'html>(html: &'html str, label: &str) -> &'html str {
    html.split("<button")
        .find(|piece| piece.contains(label))
        .expect("the button is rendered")
}
