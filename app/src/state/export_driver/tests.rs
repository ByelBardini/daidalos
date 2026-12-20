use std::future::Future;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::OnceLock;
use std::task::{Context, Waker};

use daidalos_core::commands::{EditCommand, History};
use daidalos_core::document::{
    AreaFill, Color, DocumentName, LayerId, ObjectAssetId, ObjectId, ObjectRef, ObjectScale,
    ObjectSize, Paint, PlacedObject, Rotation, ShapeId,
};
use daidalos_core::export::{AreaChoice, Flow, ImageFormat, export_image};
use daidalos_core::geometry::{PixelsPerCell, ShapeGeometry, WorldPoint, WorldRect};
use dioxus::core::{RuntimeGuard, ScopeId, VNode, VirtualDom};
use dioxus::prelude::Element;
use uuid::Uuid;

use super::*;
use crate::editor::export_options::FormatChoice;
use crate::services::{
    ExportFile, InMemoryExportSink, InMemoryObjectStore, InMemoryTextureStore, SaveKind,
    ScriptedSavePicker, SinkError,
};

mod lorkarium;
mod master;
mod save_dialog;

const DESTINATION: &str = "saida/Cripta.png";

/// Guarda os trabalhos para o teste rodar quando quiser.
#[derive(Default)]
struct HeldExecutor {
    jobs: Mutex<Vec<Box<dyn FnOnce() + Send>>>,
}

impl ExportExecutor for HeldExecutor {
    fn run(&self, job: Box<dyn FnOnce() + Send>) {
        lock(&self.jobs).push(job);
    }
}

impl HeldExecutor {
    fn held(&self) -> usize {
        lock(&self.jobs).len()
    }

    /// Numa thread à parte, para um pânico do trabalho não derrubar o teste.
    fn run_held(&self) {
        let jobs: Vec<_> = lock(&self.jobs).drain(..).collect();
        for job in jobs {
            let _ = std::thread::spawn(job).join();
        }
    }
}

/// Marca o cancelamento na primeira escrita, quando as faixas já acabaram.
#[derive(Default)]
struct CancellingSink {
    disk: InMemoryExportSink,
    flag: Arc<OnceLock<Arc<AtomicBool>>>,
}

struct CancellingFile {
    file: Box<dyn ExportFile>,
    flag: Arc<OnceLock<Arc<AtomicBool>>>,
}

impl ExportSink for CancellingSink {
    fn open(&self, destination: &Path) -> Result<Box<dyn ExportFile>, SinkError> {
        let file = self.disk.open(destination)?;
        let flag = Arc::clone(&self.flag);
        Ok(Box::new(CancellingFile { file, flag }))
    }
}

impl Write for CancellingFile {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if let Some(flag) = self.flag.get() {
            flag.store(true, Ordering::SeqCst);
        }
        self.file.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

impl ExportFile for CancellingFile {
    fn commit(self: Box<Self>) -> Result<(), SinkError> {
        self.file.commit()
    }
}

struct PanickingSink;

impl ExportSink for PanickingSink {
    #[expect(clippy::panic, reason = "o fake é um trabalho que morre no meio")]
    fn open(&self, _destination: &Path) -> Result<Box<dyn ExportFile>, SinkError> {
        panic!("the export worker dies here")
    }
}

/// Os fakes respondem na hora: uma consulta basta.
fn answered(request: impl Future<Output = ()>) {
    let mut context = Context::from_waker(Waker::noop());
    assert!(pin!(request).poll(&mut context).is_ready());
}

fn empty_app() -> Element {
    VNode::empty()
}

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).expect("inside the world")
}

fn run(map: &mut MapDocument, command: EditCommand) {
    History::default()
        .execute(map, command)
        .expect("the command applies");
}

/// Uma sala de `side` × `side` células no Chão, num mapa chamado `name`.
fn room(name: &str, side: f32) -> MapDocument {
    let mut map = MapDocument::new(DocumentName::new(name).expect("a valid name"));
    let corners = WorldRect::from_corners(point(0.0, 0.0), point(side, side));
    let shape = AreaFill::new(
        ShapeId::from_uuid(Uuid::from_u128(1)),
        ShapeGeometry::rect(corners).expect("a rectangle with area"),
        Some(Paint::Solid(Color::rgb(80, 60, 40))),
        None,
    );
    let layer = LayerId::FIRST;
    run(&mut map, EditCommand::AddShape { layer, shape });
    map
}

fn options() -> ExportOptions {
    ExportOptions {
        format: ImageFormat::Png,
        pixels_per_cell: PixelsPerCell::DEFAULT,
        layers: vec![LayerId::FIRST, LayerId::THIRD],
        grid: false,
        lighting: false,
        token_layers: Vec::new(),
        area: AreaChoice::Content,
    }
}

struct Silent;

impl daidalos_core::export::ExportProgress for Silent {
    fn report(&mut self, _: u8) -> Flow {
        Flow::Continue
    }
}

/// Os bytes que o core gera para `map`, sem passar pelo driver.
fn expected_image(map: &MapDocument) -> Vec<u8> {
    let textures = InMemoryTextureStore::default();
    let assets = PackRenderAssets::load(map, &textures, &InMemoryObjectStore::default());
    let mut bytes = Vec::new();
    export_image(map, &options(), &assets, &mut Silent, &mut bytes).expect("exports");
    bytes
}

struct Fixture {
    driver: ExportDriver,
    picker: Arc<ScriptedSavePicker>,
    executor: Arc<HeldExecutor>,
    status: Signal<ExportStatus>,
    memory: Signal<ExportMemory>,
    events: UnboundedReceiver<JobEvent>,
    _runtime: RuntimeGuard,
    _dom: VirtualDom,
}

impl Fixture {
    /// O "Salvar como" responde `answers`, em ordem; a gravação vai a `sink`.
    fn new(answers: Vec<Option<PathBuf>>, sink: Arc<dyn ExportSink>) -> Self {
        // O `Signal` só nasce e só é escrito dentro de um runtime do Dioxus.
        let dom = VirtualDom::new(empty_app);
        let runtime = RuntimeGuard::new(dom.runtime());
        let status = dom.in_scope(ScopeId::ROOT, || Signal::new(ExportStatus::default()));
        let memory = dom.in_scope(ScopeId::ROOT, || Signal::new(ExportMemory::default()));
        let picker = Arc::new(ScriptedSavePicker::new(answers));
        let executor = Arc::new(HeldExecutor::default());
        let ports = ExportPorts {
            picker: picker.clone(),
            sink,
            textures: Arc::new(InMemoryTextureStore::default()),
            objects: Arc::new(InMemoryObjectStore::default()),
            executor: executor.clone(),
        };
        let driver = ExportDriver::new(ports, status, memory);
        let events = lock(&driver.events).take().expect("nobody listens yet");
        Self {
            driver,
            picker,
            executor,
            status,
            memory,
            events,
            _runtime: runtime,
            _dom: dom,
        }
    }

    fn start(&self, map: &MapDocument, options: ExportOptions, name: &str) {
        answered(self.driver.start(map, options, name));
    }

    fn start_lorkarium(&self, map: &MapDocument, options: ExportOptions, name: &str) {
        answered(self.driver.start_lorkarium(map, options, name));
    }

    fn status(&self) -> ExportStatus {
        self.status.peek().clone()
    }

    /// Roda o que está na fila e devolve o estado depois de cada aviso.
    fn finish_jobs(&mut self) -> Vec<ExportStatus> {
        self.executor.run_held();
        let mut seen = Vec::new();
        while let Ok(event) = self.events.try_recv() {
            self.driver.apply(&event);
            seen.push(self.status());
        }
        seen
    }
}

fn saving_to_memory(answers: usize) -> (Fixture, Arc<InMemoryExportSink>) {
    let sink = Arc::new(InMemoryExportSink::default());
    let picked = vec![Some(PathBuf::from(DESTINATION)); answers];
    (Fixture::new(picked, sink.clone()), sink)
}

fn running(percent: u8) -> ExportStatus {
    ExportStatus::Running {
        file_name: "Cripta.png".to_owned(),
        percent,
    }
}

fn done(missing_objects: u32) -> ExportStatus {
    ExportStatus::Done {
        path: PathBuf::from(DESTINATION),
        file_name: "Cripta.png".to_owned(),
        missing_objects,
    }
}

fn percent_of(status: &ExportStatus) -> Option<u8> {
    match status {
        ExportStatus::Running { percent, .. } => Some(*percent),
        _ => None,
    }
}

fn reason_of(status: &ExportStatus) -> Option<ExportFailure> {
    match status {
        ExportStatus::Failed { reason, .. } => Some(*reason),
        _ => None,
    }
}

#[test]
fn a_started_export_climbs_to_done_and_commits_the_file() {
    let (mut fixture, sink) = saving_to_memory(1);
    let map = room("Cripta", 20.0);
    fixture.start(&map, options(), "Cripta");
    assert_eq!(fixture.status(), running(0));

    let seen = fixture.finish_jobs();

    let percents: Vec<u8> = seen.iter().filter_map(percent_of).collect();
    assert!(percents.len() > 2, "several bands: {percents:?}");
    assert!(percents.is_sorted_by(|a, b| a < b), "{percents:?}");
    assert_eq!(seen.last(), Some(&done(0)));
    let written = sink.committed(Path::new(DESTINATION));
    assert_eq!(written, Some(expected_image(&map)));
}

#[test]
fn the_save_dialog_suggests_the_map_name_without_forbidden_characters() {
    let (fixture, _) = saving_to_memory(1);
    fixture.start(&room("Cripta: A/B?", 2.0), options(), "Cripta: A/B?");
    let asked = vec![("Cripta AB".to_owned(), SaveKind::Image(ImageFormat::Png))];
    assert_eq!(fixture.picker.asked(), asked);
}

#[test]
fn a_cancelled_save_dialog_changes_nothing() {
    let sink = Arc::new(InMemoryExportSink::default());
    let fixture = Fixture::new(vec![None], sink);
    let mut chosen = options();
    chosen.format = ImageFormat::WebpLossless;
    fixture.start(&room("Cripta", 2.0), chosen, "Cripta");
    assert_eq!(fixture.status(), ExportStatus::Idle);
    assert_eq!(fixture.executor.held(), 0);
    assert_eq!(*fixture.memory.peek(), ExportMemory::default());
}

#[test]
fn the_chosen_options_are_remembered_for_the_next_export() {
    let (fixture, _) = saving_to_memory(1);
    let mut chosen = options();
    chosen.format = ImageFormat::WebpLossless;
    fixture.start(&room("Cripta", 2.0), chosen, "Cripta");
    let memory = *fixture.memory.peek();
    assert_eq!(memory.format, FormatChoice::Webp);
    assert!(memory.lossless && !memory.lighting);
}

#[test]
fn a_second_start_while_running_is_ignored() {
    let (fixture, _) = saving_to_memory(2);
    fixture.start(&room("Cripta", 2.0), options(), "Cripta");
    fixture.start(&room("Outra", 2.0), options(), "Cripta");
    assert_eq!(fixture.picker.asked().len(), 1);
    assert_eq!(fixture.executor.held(), 1);
}

#[test]
fn editing_the_map_after_start_does_not_change_the_file() {
    let (mut fixture, sink) = saving_to_memory(1);
    let mut map = room("Cripta", 4.0);
    let at_click = expected_image(&map);
    fixture.start(&map, options(), "Cripta");
    let layer = LayerId::FIRST;
    let id = ShapeId::from_uuid(Uuid::from_u128(1));
    run(
        &mut map,
        EditCommand::RemoveShapes {
            layer,
            ids: vec![id],
        },
    );
    fixture.finish_jobs();
    assert_eq!(sink.committed(Path::new(DESTINATION)), Some(at_click));
}

#[test]
fn objects_without_an_image_are_counted_when_done() {
    let (mut fixture, _) = saving_to_memory(1);
    let mut map = room("Cripta", 4.0);
    let object = PlacedObject {
        id: ObjectId::from_uuid(Uuid::from_u128(9)),
        asset: ObjectRef::Builtin {
            id: ObjectAssetId::new("sumido").expect("a valid id"),
        },
        position: point(1.0, 1.0),
        size: ObjectSize::new(1.0, 1.0).expect("a valid size"),
        rotation: Rotation::new(0.0).expect("finite"),
        scale: ObjectScale::DEFAULT,
        flip_x: false,
        flip_y: false,
        light: None,
        blocks_light: false,
        tint: None,
        group: None,
    };
    let layer = LayerId::THIRD;
    let objects = vec![object];
    run(&mut map, EditCommand::AddObjects { layer, objects });
    fixture.start(&map, options(), "Cripta");
    fixture.finish_jobs();
    assert_eq!(fixture.status(), done(1));
}

#[test]
fn cancelling_before_the_bands_writes_nothing_and_goes_idle() {
    let (mut fixture, sink) = saving_to_memory(1);
    fixture.start(&room("Cripta", 2.0), options(), "Cripta");
    fixture.driver.cancel();
    assert_eq!(fixture.status(), ExportStatus::Idle);
    fixture.finish_jobs();
    assert_eq!(fixture.status(), ExportStatus::Idle);
    assert_eq!(sink.committed(Path::new(DESTINATION)), None);
}

#[test]
fn cancelling_during_the_encoding_discards_the_file() {
    let sink = Arc::new(CancellingSink::default());
    let picked = vec![Some(PathBuf::from(DESTINATION))];
    let mut fixture = Fixture::new(picked, sink.clone());
    fixture.start(&room("Cripta", 2.0), options(), "Cripta");
    let current = lock(&fixture.driver.jobs);
    let flag = current.current.as_ref().map(|job| job.cancelled.clone());
    drop(current);
    sink.flag
        .set(flag.expect("a job is running"))
        .expect("set once");
    fixture.finish_jobs();
    assert_eq!(sink.disk.committed(Path::new(DESTINATION)), None);
    assert_eq!(sink.disk.discarded(), 1);
}

#[test]
fn a_cancelled_job_does_not_speak_for_the_next_one() {
    let (mut fixture, sink) = saving_to_memory(2);
    fixture.start(&room("Cripta", 2.0), options(), "Cripta");
    fixture.driver.cancel();
    fixture.start(&room("Cripta", 2.0), options(), "Cripta");
    let seen = fixture.finish_jobs();
    let failures = seen.iter().filter_map(reason_of).count();
    assert_eq!(failures, 0, "{seen:?}");
    assert_eq!(fixture.status(), done(0));
    assert!(sink.committed(Path::new(DESTINATION)).is_some());
}

#[test]
fn a_full_disk_fails_and_retry_writes_the_same_destination() {
    let sink = Arc::new(InMemoryExportSink::failing_once(io::ErrorKind::StorageFull));
    let picked = vec![Some(PathBuf::from(DESTINATION))];
    let mut fixture = Fixture::new(picked, sink.clone());
    fixture.start(&room("Cripta", 2.0), options(), "Cripta");
    fixture.finish_jobs();
    let failed = fixture.status();
    assert_eq!(reason_of(&failed), Some(ExportFailure::DiskFull));
    assert!(matches!(&failed, ExportStatus::Failed { file_name, .. } if file_name == "Cripta.png"));
    assert_eq!(sink.committed(Path::new(DESTINATION)), None);

    fixture.driver.retry();
    assert_eq!(fixture.status(), running(0));
    fixture.finish_jobs();

    assert_eq!(fixture.status(), done(0));
    assert!(sink.committed(Path::new(DESTINATION)).is_some());
    assert_eq!(fixture.picker.asked().len(), 1);
}

#[test]
fn a_worker_that_panics_fails_instead_of_running_forever() {
    let picked = vec![Some(PathBuf::from(DESTINATION))];
    let mut fixture = Fixture::new(picked, Arc::new(PanickingSink));
    fixture.start(&room("Cripta", 2.0), options(), "Cripta");
    fixture.finish_jobs();
    assert_eq!(reason_of(&fixture.status()), Some(ExportFailure::Other));
}

#[test]
fn dismiss_clears_what_finished_and_keeps_what_runs() {
    let (mut fixture, _) = saving_to_memory(1);
    fixture.start(&room("Cripta", 2.0), options(), "Cripta");
    fixture.driver.dismiss();
    assert_eq!(fixture.status(), running(0));
    fixture.finish_jobs();
    fixture.driver.dismiss();
    assert_eq!(fixture.status(), ExportStatus::Idle);
}

#[test]
fn retry_without_a_failure_does_nothing() {
    let (fixture, _) = saving_to_memory(1);
    fixture.driver.retry();
    assert_eq!(fixture.status(), ExportStatus::Idle);
    assert_eq!(fixture.executor.held(), 0);
}

#[test]
fn the_listening_loop_takes_the_news_to_the_state() {
    let (mut fixture, _) = saving_to_memory(1);
    // Devolve o canal que a fábrica tomou para si.
    let events = std::mem::replace(&mut fixture.events, unbounded_channel().1);
    *lock(&fixture.driver.events) = Some(events);
    fixture.start(&room("Cripta", 2.0), options(), "Cripta");
    fixture.executor.run_held();
    let mut listening = pin!(fixture.driver.run());
    let mut context = Context::from_waker(Waker::noop());
    assert!(listening.as_mut().poll(&mut context).is_pending());
    assert_eq!(fixture.status(), done(0));
}
