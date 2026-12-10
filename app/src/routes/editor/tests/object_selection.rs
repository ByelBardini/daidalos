//! A Selecionar na camada de Objetos: mover, girar, escalar, espelhar,
//! duplicar e apagar na moldura, um Ctrl+Z por gesto. E o objeto ausente que
//! volta ao mapa assim que é importado.

use std::rc::Rc;
use std::sync::Arc;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    DocumentName, LayerId, MapDocument, ObjectId, ObjectRef, ObjectScale, ObjectSize, PlacedObject,
    Rotation,
};
use dioxus::core::ElementId;
use dioxus::html::{
    Modifiers, PlatformEventData, SerializedFormData, SerializedHtmlEventConverter,
    set_event_converter,
};
use dioxus::prelude::*;
use uuid::Uuid;

use super::super::EditorFrame;
use super::drawing::{Hand, Snapshot, click, drag, pan_one_cell, point, pointer, watched_frame};
use super::map_editing::{press, settle};
use crate::editor::map_editing::MapEditing;
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{Listeners, mount, mouse, rerender};
use crate::services::{
    InMemoryObjectStore, ObjectPack, ObjectStore, PickedTexture, ScriptedFilePicker,
    TextureFilePicker,
};

struct Scene {
    dom: VirtualDom,
    frame: ElementId,
    viewport: ElementId,
    snapshot: Snapshot,
}

/// Dois barris em (2, 2) e (6, 2), a Selecionar ativa e a origem do mundo em
/// (−1, −1) da tela.
fn two_barrels() -> Scene {
    let (mut dom, listeners, snapshot) = watched_frame();
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    let frame = listeners.of("keydown")[0];
    pan_one_cell(&mut dom, viewport);
    mouse(&dom, "click", listeners.with_attr("title", "Objetos"));
    rerender(&mut dom);
    let tool = press(&mut dom, frame, "o", Modifiers::empty());
    mouse(&dom, "click", tool.with_attr("title", "Barril"));
    rerender(&mut dom);
    click(&mut dom, viewport, (210.0, 210.0));
    click(&mut dom, viewport, (490.0, 210.0));
    press(&mut dom, frame, "v", Modifiers::empty());
    Scene {
        dom,
        frame,
        viewport,
        snapshot,
    }
}

impl Scene {
    fn objects(&self) -> Vec<PlacedObject> {
        let document = self.snapshot.document();
        let layer = document.layer(LayerId::THIRD).expect("the objects layer");
        layer.objects().to_vec()
    }

    fn click(&mut self, at: (f64, f64)) -> Listeners {
        click(&mut self.dom, self.viewport, at)
    }

    fn drag(&mut self, from: (f64, f64), to: (f64, f64)) {
        drag(&mut self.dom, self.viewport, Hand::LEFT, [from, to]);
    }

    fn key(&mut self, key: &str, modifiers: Modifiers) {
        press(&mut self.dom, self.frame, key, modifiers);
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }
}

#[test]
fn clicking_shows_the_handles_the_bar_and_the_hint() {
    let mut scene = two_barrels();
    scene.click((210.0, 210.0));
    let html = scene.html();
    for text in [
        "1 objeto selecionado",
        "class=\"selection-box\"",
        "class=\"rotate-handle\"",
        "Duplicar",
        "Apagar",
        "Arraste para mover · cantos escalam · alça redonda gira · Ctrl+D duplica · Del apaga",
    ] {
        assert!(html.contains(text), "{text}: {html}");
    }
    assert_eq!(
        html.matches("class=\"selection-handle\"").count(),
        4,
        "{html}"
    );
}

#[test]
fn moving_a_group_is_one_step_of_undo_and_previews_while_dragging() {
    let mut scene = two_barrels();
    scene.drag((35.0, 35.0), (560.0, 280.0));
    assert!(scene.html().contains("2 objetos selecionados"));

    pointer(
        &mut scene.dom,
        scene.viewport,
        Hand::LEFT,
        ("mousedown", (210.0, 210.0)),
    );
    pointer(
        &mut scene.dom,
        scene.viewport,
        Hand::LEFT,
        ("mousemove", (210.0, 350.0)),
    );
    // A caixa já vai junto: o topo do primeiro barril desce a (4 − h/2 + 1) × 70.
    let top = (5.0 - scene.objects()[0].size.height() / 2.0) * 70.0;
    let html = scene.html();
    let preview = format!("y=\"{}\"", top - 4.0);
    assert!(html.contains(&preview), "{preview}: {html}");
    assert_eq!(scene.objects()[0].position, point(2.0, 2.0));
    pointer(
        &mut scene.dom,
        scene.viewport,
        Hand::LEFT,
        ("mouseup", (210.0, 350.0)),
    );
    let moved = scene.objects();
    assert_eq!(moved[0].position, point(2.0, 4.0));
    assert_eq!(moved[1].position, point(6.0, 4.0));

    scene.key("z", Modifiers::CONTROL);
    assert_eq!(scene.objects()[1].position, point(6.0, 2.0));
    assert_eq!(scene.objects()[0].position, point(2.0, 2.0));
}

#[test]
fn the_round_handle_turns_and_a_corner_scales() {
    let mut scene = two_barrels();
    scene.click((210.0, 210.0));
    let size = scene.objects()[0].size;
    let half = f64::from(size.height()) * 35.0;
    scene.drag((210.0, 210.0 - half - 33.0), (310.0, 210.0));
    assert_eq!(scene.objects()[0].rotation.degrees(), 90.0);

    let bounds = scene.objects()[0].bounds();
    let screen = |value: f32| f64::from(value + 1.0) * 70.0;
    let corner = (screen(bounds.max().x()), screen(bounds.max().y()));
    let twice = (corner.0 * 2.0 - 210.0, corner.1 * 2.0 - 210.0);
    scene.drag(corner, twice);
    assert!((scene.objects()[0].scale.get() - 2.0).abs() < 1e-3);
}

#[test]
fn keys_mirror_duplicate_and_delete() {
    let mut scene = two_barrels();
    scene.click((210.0, 210.0));
    scene.key("x", Modifiers::empty());
    assert!(scene.objects()[0].flip_x);

    scene.key("d", Modifiers::CONTROL);
    let objects = scene.objects();
    assert_eq!(objects.len(), 3, "{objects:?}");
    assert_eq!(objects[2].position, point(2.5, 2.5));
    assert!(scene.html().contains("1 objeto selecionado"));

    scene.key("Delete", Modifiers::empty());
    assert_eq!(scene.objects().len(), 2);
    assert!(!scene.html().contains("selecionado"));
}

#[test]
fn the_bar_duplicates_and_deletes() {
    let mut scene = two_barrels();
    let bar = scene.click((210.0, 210.0));
    mouse(
        &scene.dom,
        "click",
        bar.with_attr("data-action", "duplicate"),
    );
    rerender(&mut scene.dom);
    assert_eq!(scene.objects().len(), 3);

    let mut scene = two_barrels();
    let bar = scene.click((210.0, 210.0));
    mouse(&scene.dom, "click", bar.with_attr("data-action", "delete"));
    rerender(&mut scene.dom);
    assert_eq!(scene.objects().len(), 1);
}

#[test]
fn a_locked_layer_selects_nothing() {
    let (mut dom, listeners, _) = watched_frame();
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    let frame = listeners.of("keydown")[0];
    pan_one_cell(&mut dom, viewport);
    mouse(&dom, "click", listeners.with_attr("title", "Objetos"));
    rerender(&mut dom);
    let tool = press(&mut dom, frame, "o", Modifiers::empty());
    mouse(&dom, "click", tool.with_attr("title", "Barril"));
    rerender(&mut dom);
    click(&mut dom, viewport, (210.0, 210.0));
    press(&mut dom, frame, "v", Modifiers::empty());
    mouse(
        &dom,
        "click",
        listeners.with_attr("aria-label", "Travar “Objetos”"),
    );
    dom.render_immediate_to_vec();
    click(&mut dom, viewport, (210.0, 210.0));
    let html = dioxus_ssr::render(&dom);
    assert!(!html.contains("selecionado"), "{html}");
    assert!(!html.contains("selection-box"), "{html}");
}

/// O mapa com um objeto importado que este computador não tem.
fn with_absent_upload(asset: ObjectRef) -> MapEditing {
    let name = DocumentName::new("Cripta").expect("valid name");
    let mut state = MapEditing::new(MapDocument::new(name));
    let object = PlacedObject {
        id: ObjectId::from_uuid(Uuid::from_u128(900)),
        asset,
        // Sem resize, o viewport do teste só desenha a célula da origem.
        position: point(0.5, 0.5),
        size: ObjectSize::new(1.0, 1.0).expect("valid size"),
        rotation: Rotation::default(),
        scale: ObjectScale::DEFAULT,
        flip_x: false,
        flip_y: false,
        light: None,
        blocks_light: false,
    };
    let command = EditCommand::AddObjects {
        layer: LayerId::THIRD,
        objects: vec![object],
    };
    state.execute(command).expect("the objects layer takes it");
    state.set_active_layer(LayerId::THIRD);
    state
}

#[component]
fn AbsentFrame(asset: ObjectRef) -> Element {
    let editing = use_signal(|| Some(with_absent_upload(asset.clone())));
    rsx! { EditorFrame { path: Vec::new(), editing, overlay: None } }
}

fn submit(dom: &mut VirtualDom, form: ElementId) {
    set_event_converter(Box::new(SerializedHtmlEventConverter));
    let data = SerializedFormData::new(String::new(), Vec::new());
    let event = PlatformEventData::new(Box::new(data));
    dom.runtime()
        .handle_event("submit", Event::new(Rc::new(event), true), form);
}

/// Regressão da fase 11: importar o arquivo que faltava não redesenhava o mapa.
#[tokio::test]
async fn importing_a_missing_object_draws_it_at_once() {
    let bytes = ObjectPack::find("mesa-larga")
        .expect("in the pack")
        .bytes
        .to_vec();
    let probe = InMemoryObjectStore::default();
    let hash = probe.import(&bytes, "mesa", 1.0).expect("valid png").hash;
    let props = AbsentFrameProps {
        asset: ObjectRef::Upload { hash },
    };
    let mut dom = VirtualDom::new_with_props(AbsentFrame, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    let store: Arc<dyn ObjectStore> = Arc::new(InMemoryObjectStore::default());
    dom.provide_root_context(store);
    let file = PickedTexture::Picked {
        bytes,
        name: "mesa.png".to_owned(),
    };
    let picker: Arc<dyn TextureFilePicker> = Arc::new(ScriptedFilePicker::new(vec![Ok(file)]));
    dom.provide_root_context(picker);
    let listeners = mount(&mut dom);
    let frame = listeners.of("keydown")[0];
    let tool = press(&mut dom, frame, "o", Modifiers::empty());
    assert!(dioxus_ssr::render(&dom).contains("data-object-missing"));

    mouse(
        &dom,
        "click",
        tool.with_attr("aria-label", "Importar imagem…"),
    );
    let mut dialog = rerender(&mut dom);
    for _ in 0..3 {
        let wait = dom.wait_for_work();
        let _ = tokio::time::timeout(std::time::Duration::from_millis(20), wait).await;
        dialog = rerender(&mut dom).and(dialog);
    }
    submit(&mut dom, dialog.with_attr("id", "import-object-form"));
    settle(&mut dom).await;

    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("<use "), "{html}");
    assert!(!html.contains("não está neste computador"), "{html}");
}

#[test]
fn the_box_and_the_round_handle_follow_the_turned_object() {
    let mut scene = two_barrels();
    scene.click((210.0, 210.0));
    let reach = f64::from(scene.objects()[0].size.height()) * 35.0 + 33.0;
    scene.drag((210.0, 210.0 - reach), (310.0, 210.0));
    // A 90° a alça fica à direita; dali até embaixo gira mais um quarto.
    let knob = format!("cx=\"{}\" cy=\"210\"", 210.0 + reach);
    let html = scene.html();
    assert!(html.contains(&knob), "{knob}: {html}");
    scene.drag((210.0 + reach, 210.0), (210.0, 310.0));
    assert_eq!(scene.objects()[0].rotation.degrees(), 180.0);
}
