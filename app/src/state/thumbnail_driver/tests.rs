use std::future::Future;
use std::pin::Pin;
use std::sync::{Mutex, PoisonError};
use std::task::{Context, Waker};

use daidalos_api::library::{MapId, UnixMillis};
use daidalos_api::maps::{MapPreview, MapResponse, MapSummary};
use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    AreaFill, Color, DocumentName, ExportArea, LayerId, MapDocument, Paint, ShapeId,
};
use daidalos_core::export::{AreaChoice, render_preview};
use daidalos_core::geometry::{CellCoord, ShapeGeometry, WorldPoint, WorldRect};
use daidalos_core::library::MapName;
use dioxus::core::{RuntimeGuard, ScopeId, VNode, VirtualDom};
use dioxus::prelude::{Element, ReadableExt, Signal};
use uuid::Uuid;

use super::*;
use crate::services::{
    InMemoryObjectStore, InMemoryTextureStore, InMemoryThumbnailStore, LibraryFailure,
    PackRenderAssets, ThumbnailStoreError,
};
use crate::state::thumbnails::data_uri;
use crate::test_support::{LibraryCall, ScriptedLibraryRepository};

/// Guarda os trabalhos para o teste rodar quando quiser.
#[derive(Default)]
struct HeldExecutor {
    jobs: Mutex<Vec<Box<dyn FnOnce() + Send>>>,
}

impl ExportExecutor for HeldExecutor {
    fn run(&self, job: Box<dyn FnOnce() + Send>) {
        self.taken().push(job);
    }
}

impl HeldExecutor {
    fn taken(&self) -> std::sync::MutexGuard<'_, Vec<Box<dyn FnOnce() + Send>>> {
        self.jobs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn held(&self) -> usize {
        self.taken().len()
    }

    fn run_held(&self) {
        let jobs: Vec<_> = self.taken().drain(..).collect();
        for job in jobs {
            job();
        }
    }

    /// Larga os trabalhos sem rodar, como um que morreu no meio.
    fn drop_held(&self) {
        self.taken().clear();
    }
}

/// Lê do cache vazio e nunca consegue gravar.
struct UnwritableThumbnailStore;

impl ThumbnailStore for UnwritableThumbnailStore {
    fn latest(&self, _: &MapId) -> Result<Option<(u64, Vec<u8>)>, ThumbnailStoreError> {
        Ok(None)
    }

    fn save(&self, _: &MapId, _: u64, _: &[u8]) -> Result<(), ThumbnailStoreError> {
        Err(ThumbnailStoreError::Storage {
            path: "thumbnails".to_owned(),
            reason: "disk full".to_owned(),
        })
    }

    fn keep_only(&self, _: &[MapId]) -> Result<(), ThumbnailStoreError> {
        Ok(())
    }
}

fn empty_app() -> Element {
    VNode::empty()
}

struct Fixture {
    driver: ThumbnailDriver,
    repository: Arc<ScriptedLibraryRepository>,
    executor: Arc<HeldExecutor>,
    thumbnails: Signal<Thumbnails>,
    _runtime: RuntimeGuard,
    _dom: VirtualDom,
}

fn fixture(repository: ScriptedLibraryRepository, store: Arc<dyn ThumbnailStore>) -> Fixture {
    let dom = VirtualDom::new(empty_app);
    let runtime = RuntimeGuard::new(dom.runtime());
    let thumbnails = dom.in_scope(ScopeId::ROOT, || Signal::new(Thumbnails::default()));
    let repository = Arc::new(repository);
    let executor = Arc::new(HeldExecutor::default());
    let ports = ThumbnailPorts {
        repository: repository.clone(),
        store,
        textures: Arc::new(InMemoryTextureStore::default()),
        objects: Arc::new(InMemoryObjectStore::default()),
        executor: executor.clone(),
    };
    Fixture {
        driver: ThumbnailDriver::new(ports, thumbnails),
        repository,
        executor,
        thumbnails,
        _runtime: runtime,
        _dom: dom,
    }
}

impl Fixture {
    fn image(&self, id: &str) -> Option<String> {
        let thumbnails = self.thumbnails.peek();
        thumbnails.image(&MapId::new(id)).map(str::to_owned)
    }

    fn documents_read(&self) -> Vec<LibraryCall> {
        self.repository.calls()
    }
}

/// Dá a vez ao laço até ele parar de novo.
fn poll(running: Pin<&mut impl Future<Output = ()>>) {
    let mut context = Context::from_waker(Waker::noop());
    let _ = running.poll(&mut context);
}

/// Roda o laço e os desenhos até não sobrar nada.
fn drain(fixture: &Fixture, mut running: Pin<&mut impl Future<Output = ()>>) {
    poll(running.as_mut());
    while fixture.executor.held() > 0 {
        fixture.executor.run_held();
        poll(running.as_mut());
    }
}

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).expect("inside the world")
}

fn apply(map: &mut MapDocument, command: EditCommand) {
    command.apply(map).expect("the command applies");
}

fn blank() -> MapDocument {
    MapDocument::new(DocumentName::new("Cripta").expect("a valid name"))
}

/// Uma sala de `side` × `side` células no Chão.
fn room(side: f32) -> MapDocument {
    let mut map = blank();
    let corners = WorldRect::from_corners(point(0.0, 0.0), point(side, side));
    let shape = AreaFill::new(
        ShapeId::from_uuid(Uuid::from_u128(1)),
        ShapeGeometry::rect(corners).expect("a rectangle with area"),
        Some(Paint::Solid(Color::rgb(80, 60, 40))),
        None,
    );
    let layer = LayerId::FIRST;
    apply(&mut map, EditCommand::AddShape { layer, shape });
    map
}

fn summary(id: &str, doc_version: u64) -> MapSummary {
    MapSummary {
        id: MapId::new(id),
        name: MapName::new("Cripta").expect("a valid name"),
        folder_id: None,
        doc_version,
        created_at: UnixMillis::new(0),
        updated_at: UnixMillis::new(0),
        tags: Vec::new(),
        preview: MapPreview::of(&blank()),
    }
}

fn response(id: &str, doc_version: u64, document: MapDocument) -> MapResponse {
    MapResponse {
        summary: summary(id, doc_version),
        document,
    }
}

fn answering(id: &str, doc_version: u64, document: MapDocument) -> ScriptedLibraryRepository {
    ScriptedLibraryRepository::default().with_get_map(Ok(response(id, doc_version, document)))
}

fn memory() -> Arc<InMemoryThumbnailStore> {
    Arc::new(InMemoryThumbnailStore::default())
}

fn saved(store: &InMemoryThumbnailStore, id: &str) -> Option<(u64, Vec<u8>)> {
    store.latest(&MapId::new(id)).expect("a valid id")
}

fn get_map(id: &str) -> LibraryCall {
    LibraryCall::GetMap(MapId::new(id))
}

#[test]
fn a_map_without_thumbnail_is_drawn_saved_and_published() {
    let store = memory();
    let fixture = fixture(answering("m-1", 3, room(4.0)), store.clone());
    let mut running = std::pin::pin!(fixture.driver.run());
    fixture.driver.request(&[summary("m-1", 3)]);
    drain(&fixture, running.as_mut());

    let (version, png) = saved(&store, "m-1").expect("a saved thumbnail");
    assert_eq!(version, 3);
    assert_eq!(fixture.image("m-1"), Some(data_uri(&png)));
    let map = room(4.0);
    let textures = InMemoryTextureStore::default();
    let assets = PackRenderAssets::load(&map, &textures, &InMemoryObjectStore::default());
    let expected = render_preview(&map, &preview_request(&map), &assets).expect("renders");
    assert_eq!(png, expected.png);
    assert_eq!(expected.width.max(expected.height), 400);
}

#[test]
fn the_picture_leaves_out_hidden_and_notes_layers() {
    let mut map = room(4.0);
    let id = LayerId::THIRD;
    apply(
        &mut map,
        EditCommand::SetLayerVisible { id, visible: false },
    );
    let request = preview_request(&map);
    let drawn: Vec<LayerId> = map
        .layers()
        .iter()
        .filter(|layer| layer.visible() && !layer.name().as_str().contains("Notas"))
        .map(daidalos_core::document::Layer::id)
        .collect();
    let notes = map
        .layers()
        .iter()
        .filter(|layer| layer.name().as_str().contains("Notas"));
    assert_eq!(notes.filter(|layer| layer.visible()).count(), 1);
    assert_eq!(request.layers, drawn);
    assert!(!request.layers.contains(&LayerId::THIRD));
    assert!(request.layers.contains(&LayerId::FIRST));
    assert_eq!(request.max_side, 400);
    assert!(request.lighting);
}

#[test]
fn the_picture_takes_the_marked_area_and_the_grid_as_the_map_has_them() {
    let mut map = room(4.0);
    assert_eq!(preview_request(&map).area, AreaChoice::Content);
    assert_eq!(preview_request(&map).grid, map.grid().visible);
    let area = ExportArea::new(CellCoord::new(0, 0), 2, 2).expect("a valid area");
    apply(&mut map, EditCommand::SetExportArea { area: Some(area) });
    assert_eq!(preview_request(&map).area, AreaChoice::Marked);
}

#[test]
fn a_cached_current_version_does_not_read_the_document() {
    let store = memory();
    store.save(&MapId::new("m-1"), 3, b"old").expect("save");
    let fixture = fixture(ScriptedLibraryRepository::default(), store);
    let mut running = std::pin::pin!(fixture.driver.run());
    fixture.driver.request(&[summary("m-1", 3)]);
    drain(&fixture, running.as_mut());
    assert_eq!(fixture.image("m-1"), Some(data_uri(b"old")));
    assert_eq!(fixture.documents_read(), Vec::new());
}

#[test]
fn an_old_version_is_shown_until_the_new_one_is_drawn() {
    let store = memory();
    store.save(&MapId::new("m-1"), 1, b"old").expect("save");
    let fixture = fixture(answering("m-1", 2, room(2.0)), store.clone());
    let mut running = std::pin::pin!(fixture.driver.run());
    fixture.driver.request(&[summary("m-1", 2)]);
    poll(running.as_mut());
    assert_eq!(fixture.image("m-1"), Some(data_uri(b"old")));
    drain(&fixture, running.as_mut());
    let (version, png) = saved(&store, "m-1").expect("a saved thumbnail");
    assert_eq!(version, 2);
    assert_eq!(fixture.image("m-1"), Some(data_uri(&png)));
}

#[test]
fn asking_twice_reads_and_draws_the_map_once() {
    let fixture = fixture(answering("m-1", 1, room(2.0)), memory());
    let mut running = std::pin::pin!(fixture.driver.run());
    fixture.driver.request(&[summary("m-1", 1)]);
    fixture.driver.request(&[summary("m-1", 1)]);
    poll(running.as_mut());
    fixture.driver.request(&[summary("m-1", 1)]);
    drain(&fixture, running.as_mut());
    assert_eq!(fixture.documents_read(), vec![get_map("m-1")]);
}

#[test]
fn maps_are_drawn_one_at_a_time_in_the_order_asked() {
    let repository = answering("m-1", 1, room(2.0)).with_get_map(Ok(response("m-2", 1, room(2.0))));
    let fixture = fixture(repository, memory());
    let mut running = std::pin::pin!(fixture.driver.run());
    fixture
        .driver
        .request(&[summary("m-1", 1), summary("m-2", 1)]);
    poll(running.as_mut());
    assert_eq!(fixture.executor.held(), 1);
    assert_eq!(fixture.documents_read(), vec![get_map("m-1")]);
    fixture.executor.run_held();
    poll(running.as_mut());
    assert_eq!(fixture.executor.held(), 1);
    assert_eq!(
        fixture.documents_read(),
        vec![get_map("m-1"), get_map("m-2")]
    );
}

#[test]
fn a_request_made_after_the_queue_emptied_is_still_drawn() {
    let repository = answering("m-1", 1, room(2.0)).with_get_map(Ok(response("m-2", 1, room(2.0))));
    let fixture = fixture(repository, memory());
    let mut running = std::pin::pin!(fixture.driver.run());
    fixture.driver.request(&[summary("m-1", 1)]);
    drain(&fixture, running.as_mut());
    fixture.driver.request(&[summary("m-2", 1)]);
    drain(&fixture, running.as_mut());
    assert!(fixture.image("m-2").is_some_and(|uri| uri.len() > 30));
}

#[test]
fn an_empty_map_saves_nothing_and_is_not_tried_again() {
    let store = memory();
    let fixture = fixture(answering("m-1", 1, blank()), store.clone());
    let mut running = std::pin::pin!(fixture.driver.run());
    fixture.driver.request(&[summary("m-1", 1)]);
    drain(&fixture, running.as_mut());
    fixture.driver.request(&[summary("m-1", 1)]);
    drain(&fixture, running.as_mut());
    assert_eq!(saved(&store, "m-1"), None);
    assert_eq!(fixture.image("m-1"), None);
    assert_eq!(fixture.documents_read(), vec![get_map("m-1")]);
}

#[test]
fn a_map_that_was_emptied_loses_the_old_picture() {
    let store = memory();
    store.save(&MapId::new("m-1"), 1, b"old").expect("save");
    let fixture = fixture(answering("m-1", 2, blank()), store);
    let mut running = std::pin::pin!(fixture.driver.run());
    fixture.driver.request(&[summary("m-1", 2)]);
    drain(&fixture, running.as_mut());
    assert_eq!(fixture.image("m-1"), None);
    fixture.driver.request(&[summary("m-1", 2)]);
    assert_eq!(fixture.image("m-1"), None);
}

#[test]
fn a_map_not_found_is_ignored_and_can_be_asked_again() {
    let repository = ScriptedLibraryRepository::default()
        .with_get_map(Err(LibraryFailure::NotFound))
        .with_get_map(Ok(response("m-1", 1, room(2.0))));
    let fixture = fixture(repository, memory());
    let mut running = std::pin::pin!(fixture.driver.run());
    fixture.driver.request(&[summary("m-1", 1)]);
    drain(&fixture, running.as_mut());
    assert_eq!(fixture.image("m-1"), None);
    fixture.driver.request(&[summary("m-1", 1)]);
    drain(&fixture, running.as_mut());
    assert!(fixture.image("m-1").is_some());
}

#[test]
fn a_document_that_cannot_be_read_is_retried_only_for_a_new_version() {
    let repository = ScriptedLibraryRepository::default()
        .with_get_map(Err(LibraryFailure::Storage))
        .with_get_map(Ok(response("m-1", 2, room(2.0))));
    let fixture = fixture(repository, memory());
    let mut running = std::pin::pin!(fixture.driver.run());
    fixture.driver.request(&[summary("m-1", 1)]);
    drain(&fixture, running.as_mut());
    fixture.driver.request(&[summary("m-1", 1)]);
    drain(&fixture, running.as_mut());
    assert_eq!(fixture.documents_read(), vec![get_map("m-1")]);
    fixture.driver.request(&[summary("m-1", 2)]);
    drain(&fixture, running.as_mut());
    assert!(fixture.image("m-1").is_some());
}

#[test]
fn a_thumbnail_that_cannot_be_saved_is_still_published() {
    let repository = answering("m-1", 1, room(2.0));
    let fixture = fixture(repository, Arc::new(UnwritableThumbnailStore));
    let mut running = std::pin::pin!(fixture.driver.run());
    fixture.driver.request(&[summary("m-1", 1)]);
    drain(&fixture, running.as_mut());
    let image = fixture.image("m-1").expect("a picture");
    assert!(image.starts_with("data:image/png;base64,iVBOR"), "{image}");
}

#[test]
fn a_drawing_that_dies_is_given_up_and_the_next_map_goes_on() {
    let repository = answering("m-1", 1, room(2.0)).with_get_map(Ok(response("m-2", 1, room(2.0))));
    let fixture = fixture(repository, memory());
    let mut running = std::pin::pin!(fixture.driver.run());
    fixture
        .driver
        .request(&[summary("m-1", 1), summary("m-2", 1)]);
    poll(running.as_mut());
    fixture.executor.drop_held();
    drain(&fixture, running.as_mut());
    fixture.driver.request(&[summary("m-1", 1)]);
    drain(&fixture, running.as_mut());
    assert_eq!(fixture.image("m-1"), None);
    assert!(fixture.image("m-2").is_some());
    assert_eq!(
        fixture.documents_read(),
        vec![get_map("m-1"), get_map("m-2")]
    );
}

#[test]
fn the_cached_door_answers_the_last_saved_picture_without_drawing() {
    let store = memory();
    store.save(&MapId::new("m-1"), 1, b"old").expect("save");
    let fixture = fixture(ScriptedLibraryRepository::default(), store);
    let mut running = std::pin::pin!(fixture.driver.run());
    let found = fixture.driver.cached(&MapId::new("m-1"));
    assert_eq!(found, Some(data_uri(b"old")));
    assert_eq!(fixture.driver.cached(&MapId::new("m-2")), None);
    drain(&fixture, running.as_mut());
    assert_eq!(fixture.documents_read(), Vec::new());
}

#[test]
fn a_second_loop_returns_instead_of_drawing_alongside() {
    let fixture = fixture(ScriptedLibraryRepository::default(), memory());
    let mut first = std::pin::pin!(fixture.driver.run());
    poll(first.as_mut());
    let mut second = std::pin::pin!(fixture.driver.run());
    let mut context = Context::from_waker(Waker::noop());
    assert!(second.as_mut().poll(&mut context).is_ready());
}
