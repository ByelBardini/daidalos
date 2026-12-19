use std::future::Future;
use std::pin::Pin;
use std::sync::{Mutex, PoisonError};
use std::task::{Context, Waker};

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    AreaFill, Color, DocumentName, LayerId, MapDocument, Paint, ShapeId,
};
use daidalos_core::geometry::{ShapeGeometry, WorldPoint, WorldRect};
use dioxus::core::{RuntimeGuard, ScopeId, VNode, VirtualDom};
use dioxus::prelude::Element;
use uuid::Uuid;

use super::*;
use crate::services::{InMemoryObjectStore, InMemoryTextureStore};

/// Guarda os trabalhos para o teste rodar quando quiser.
#[derive(Default)]
struct HeldExecutor {
    jobs: Mutex<Vec<Box<dyn FnOnce() + Send>>>,
    started: Mutex<usize>,
}

impl ExportExecutor for HeldExecutor {
    fn run(&self, job: Box<dyn FnOnce() + Send>) {
        *self.started.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        self.jobs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(job);
    }
}

impl HeldExecutor {
    fn started(&self) -> usize {
        *self.started.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn take(&self) -> Vec<Box<dyn FnOnce() + Send>> {
        let mut jobs = self.jobs.lock().unwrap_or_else(PoisonError::into_inner);
        jobs.drain(..).collect()
    }

    fn run_held(&self) {
        self.take().into_iter().for_each(|job| job());
    }
}

fn empty_app() -> Element {
    VNode::empty()
}

struct Fixture {
    render: MinimapRender,
    executor: Arc<HeldExecutor>,
    editing: Signal<Option<MapEditing>>,
    image: Signal<Option<MinimapImage>>,
    _runtime: RuntimeGuard,
    _dom: VirtualDom,
}

fn fixture() -> Fixture {
    let dom = VirtualDom::new(empty_app);
    let runtime = RuntimeGuard::new(dom.runtime());
    let document = MapDocument::new(DocumentName::new("Cripta").unwrap());
    let editing = dom.in_scope(ScopeId::ROOT, || {
        Signal::new(Some(MapEditing::new(document)))
    });
    let image = dom.in_scope(ScopeId::ROOT, || Signal::new(None));
    let executor = Arc::new(HeldExecutor::default());
    let ports = MinimapPorts {
        textures: Arc::new(InMemoryTextureStore::default()),
        objects: Arc::new(InMemoryObjectStore::default()),
        executor: executor.clone(),
    };
    Fixture {
        render: MinimapRender::new(ports, editing, image),
        executor,
        editing,
        image,
        _runtime: runtime,
        _dom: dom,
    }
}

impl Fixture {
    fn execute(&self, command: EditCommand) {
        let mut editing = self.editing;
        editing.write().as_mut().unwrap().execute(command).unwrap();
        self.render.edited();
    }

    /// Um retângulo de `columns` células na camada "Chão"; a imagem cobre uma
    /// célula de margem de cada lado.
    fn paint(&self, id: u128, columns: f32) {
        let min = WorldPoint::new(0.0, 0.0).unwrap();
        let max = WorldPoint::new(columns, 2.0).unwrap();
        let shape = AreaFill::new(
            ShapeId::from_uuid(Uuid::from_u128(id)),
            ShapeGeometry::rect(WorldRect::from_corners(min, max)).unwrap(),
            Some(Paint::Solid(Color::rgb(80, 60, 40))),
            None,
        );
        self.execute(EditCommand::AddShape {
            layer: LayerId::FIRST,
            shape,
        });
    }

    fn area_columns(&self) -> Option<u32> {
        self.image.peek().as_ref().map(|image| image.area.columns())
    }
}

/// Dá a vez ao laço até ele parar de novo.
async fn settle(running: &mut Pin<&mut impl Future<Output = ()>>, millis: u64) {
    let mut context = Context::from_waker(Waker::noop());
    let _ = running.as_mut().poll(&mut context);
    tokio::time::advance(Duration::from_millis(millis)).await;
    let _ = running.as_mut().poll(&mut context);
}

#[tokio::test(start_paused = true)]
async fn revisions_within_half_a_second_make_one_drawing_a_second_after_the_last() {
    let fixture = fixture();
    let render = fixture.render.clone();
    let mut running = std::pin::pin!(render.run());
    for id in 1..=3 {
        fixture.paint(id, 3.0);
        settle(&mut running, 250).await;
    }
    settle(&mut running, 700).await;
    assert_eq!(fixture.executor.started(), 0);
    settle(&mut running, 100).await;
    assert_eq!(fixture.executor.started(), 1);
    fixture.executor.run_held();
    settle(&mut running, 5000).await;
    assert_eq!(fixture.executor.started(), 1);
    assert_eq!(fixture.area_columns(), Some(5));
    let shown = fixture.image.peek();
    assert!(
        shown
            .as_ref()
            .unwrap()
            .uri
            .starts_with("data:image/png;base64,")
    );
}

#[tokio::test(start_paused = true)]
async fn revisions_during_a_drawing_make_only_one_more_of_the_newest() {
    let fixture = fixture();
    let render = fixture.render.clone();
    let mut running = std::pin::pin!(render.run());
    fixture.paint(1, 3.0);
    settle(&mut running, 1000).await;
    fixture.paint(2, 6.0);
    fixture.paint(3, 9.0);
    settle(&mut running, 3000).await;
    assert_eq!(fixture.executor.started(), 1);
    fixture.executor.run_held();
    settle(&mut running, 1000).await;
    assert_eq!(fixture.executor.started(), 2);
    fixture.executor.run_held();
    settle(&mut running, 5000).await;
    assert_eq!(fixture.executor.started(), 2);
    assert_eq!(fixture.area_columns(), Some(11));
}

#[tokio::test(start_paused = true)]
async fn emptied_map_clears_the_image() {
    let fixture = fixture();
    let render = fixture.render.clone();
    let mut running = std::pin::pin!(render.run());
    fixture.paint(1, 3.0);
    settle(&mut running, 1000).await;
    fixture.executor.run_held();
    settle(&mut running, 0).await;
    assert_eq!(fixture.area_columns(), Some(5));
    fixture.execute(EditCommand::SetLayerVisible {
        id: LayerId::FIRST,
        visible: false,
    });
    settle(&mut running, 1000).await;
    fixture.executor.run_held();
    settle(&mut running, 0).await;
    assert_eq!(fixture.area_columns(), None);
}

#[tokio::test(start_paused = true)]
async fn drawing_that_dies_keeps_the_previous_image() {
    let fixture = fixture();
    let render = fixture.render.clone();
    let mut running = std::pin::pin!(render.run());
    fixture.paint(1, 3.0);
    settle(&mut running, 1000).await;
    fixture.executor.run_held();
    settle(&mut running, 0).await;
    fixture.paint(2, 6.0);
    settle(&mut running, 1000).await;
    drop(fixture.executor.take());
    settle(&mut running, 0).await;
    assert_eq!(fixture.area_columns(), Some(5));
}

#[test]
fn drawing_leaves_out_grid_notes_and_hidden_layers() {
    let fixture = fixture();
    fixture.execute(EditCommand::SetLayerVisible {
        id: LayerId::FIRST,
        visible: false,
    });
    let document = fixture.render.document().unwrap();
    let drawn: Vec<LayerId> = document
        .layers()
        .iter()
        .filter(|layer| layer.visible() && !layer.name().as_str().contains("Notas"))
        .map(Layer::id)
        .collect();
    let request = preview_request(&document);
    assert_eq!(request.layers, drawn);
    assert!(!request.layers.contains(&LayerId::FIRST));
    assert!(request.layers.contains(&LayerId::SECOND));
    assert!(!request.grid);
    assert!(request.lighting);
    assert_eq!(request.area, AreaChoice::Content);
    assert_eq!(request.max_side, 400);
}
