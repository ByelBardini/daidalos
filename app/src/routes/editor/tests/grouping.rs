//! Grupo na moldura: o clique num membro pega o grupo, o duplo clique isola o
//! item e, na parede já isolada, divide o segmento.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    Color, DocumentName, GroupId, LayerId, MapDocument, Paint, Wall, WallId, WallThickness,
};
use dioxus::core::ElementId;
use dioxus::html::Modifiers;
use dioxus::prelude::*;
use uuid::Uuid;

use super::super::EditorFrame;
use super::drawing::{Hand, click, pan_one_cell, point, pointer};
use super::map_editing::press;
use crate::editor::map_editing::MapEditing;
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{mount, mouse};
use crate::services::IdSource;
use crate::test_support::SequentialIdSource;

#[derive(Clone, Default)]
struct Walls(Rc<RefCell<Vec<Wall>>>);

impl PartialEq for Walls {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// Parede reta de `(1, y)` a `(9, y)`, do grupo 50.
fn wall(n: u128, y: f32) -> Wall {
    let id = WallId::from_uuid(Uuid::from_u128(n));
    let points = vec![point(1.0, y), point(9.0, y)];
    let paint = Paint::Solid(Color::rgb(0, 0, 0));
    Wall::new(id, points, false, WallThickness::DEFAULT, paint, vec![])
        .expect("valid wall")
        .with_group(Some(GroupId::from_uuid(Uuid::from_u128(50))))
}

#[component]
fn GroupedFrame(walls: Walls) -> Element {
    let editing = use_signal(|| {
        let name = DocumentName::new("Cripta").expect("valid name");
        let mut state = MapEditing::new(MapDocument::new(name));
        for wall in [wall(1, 1.0), wall(2, 3.0)] {
            let layer = LayerId::SECOND;
            let add = EditCommand::AddWall { layer, wall };
            state.execute(add).expect("accepted wall");
        }
        Some(state)
    });
    if let Some(state) = editing.read().as_ref() {
        let layer = state.document().layer(LayerId::SECOND);
        walls
            .0
            .replace(layer.expect("walls layer").walls().to_vec());
    }
    rsx! { EditorFrame { path: Vec::new(), editing, overlay: None } }
}

struct Scene {
    dom: VirtualDom,
    viewport: ElementId,
    walls: Walls,
}

/// As duas paredes agrupadas, a camada de Paredes ativa e a Selecionar.
fn scene() -> Scene {
    let walls = Walls::default();
    let props = GroupedFrameProps {
        walls: walls.clone(),
    };
    let mut dom = VirtualDom::new_with_props(GroupedFrame, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    let ids: Arc<dyn IdSource> = Arc::new(SequentialIdSource::default());
    dom.provide_root_context(ids);
    let listeners = mount(&mut dom);
    let viewport = listeners.with_attr("aria-label", "Viewport do mapa");
    let frame = listeners.of("keydown")[0];
    pan_one_cell(&mut dom, viewport);
    mouse(&dom, "click", listeners.with_attr("title", "Paredes"));
    dom.render_immediate_to_vec();
    press(&mut dom, frame, "v", Modifiers::empty());
    Scene {
        dom,
        viewport,
        walls,
    }
}

impl Scene {
    fn click(&mut self, at: (f64, f64)) {
        click(&mut self.dom, self.viewport, at);
    }

    /// Os dois cliques que o webview entrega antes do `dblclick`.
    fn double_click(&mut self, at: (f64, f64)) {
        self.click(at);
        self.click(at);
        pointer(&mut self.dom, self.viewport, Hand::LEFT, ("dblclick", at));
    }

    fn points(&self) -> Vec<usize> {
        let walls = self.walls.0.borrow();
        walls.iter().map(|wall| wall.points().len()).collect()
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }
}

#[test]
fn clicking_a_grouped_wall_selects_the_group() {
    let mut scene = scene();
    scene.click((350.0, 140.0));
    let html = scene.html();
    assert!(html.contains("2 paredes selecionadas"), "{html}");
}

#[test]
fn double_click_isolates_the_wall_first_and_only_then_splits_it() {
    let mut scene = scene();
    scene.double_click((420.0, 140.0));
    let html = scene.html();
    assert!(html.contains("1 parede selecionada"), "{html}");
    assert_eq!(scene.points(), [2, 2]);
    scene.double_click((420.0, 140.0));
    assert_eq!(scene.points(), [3, 2]);
}
