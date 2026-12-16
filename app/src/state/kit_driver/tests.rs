use std::future::Future;
use std::path::PathBuf;
use std::pin::pin;
use std::task::{Context, Waker};

use daidalos_core::document::ContentHash;
use daidalos_core::texture::TextureImage;
use dioxus::core::{RuntimeGuard, ScopeId, VNode, VirtualDom};

use super::*;
use crate::services::{
    InMemoryKitStore, Kit, ObjectStoreError, ScriptedFolderPicker, UploadedObject,
};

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

struct FakeFolderOpener(Arc<dyn KitFolder>);

impl KitFolderOpener for FakeFolderOpener {
    fn open(&self, _path: &Path) -> Arc<dyn KitFolder> {
        Arc::clone(&self.0)
    }
}

struct PanickingObjectStore;

impl ObjectStore for PanickingObjectStore {
    fn import(&self, _: &[u8], _: &str, _: f32) -> Result<UploadedObject, ObjectStoreError> {
        unreachable!("kits never list their objects")
    }

    #[expect(clippy::panic, reason = "o fake é um trabalho que morre no meio")]
    fn keep(&self, _: &[u8]) -> Result<TextureImage, ObjectStoreError> {
        panic!("the kit worker dies here")
    }

    fn list(&self) -> Result<Vec<UploadedObject>, ObjectStoreError> {
        Ok(Vec::new())
    }

    fn load(&self, _: &ContentHash) -> Result<Option<Vec<u8>>, ObjectStoreError> {
        Ok(None)
    }
}

/// Índice que fica ilegível enquanto `broken` estiver marcado.
#[derive(Default)]
struct BreakableKitStore {
    kits: InMemoryKitStore,
    broken: AtomicBool,
}

impl KitStore for BreakableKitStore {
    fn list(&self) -> Result<Vec<Kit>, KitStoreError> {
        if self.broken.load(Ordering::SeqCst) {
            return Err(KitStoreError::CorruptIndex {
                path: "index.json".to_owned(),
                reason: "expected a list".to_owned(),
            });
        }
        self.kits.list()
    }

    fn save(&self, kit: Kit) -> Result<(), KitStoreError> {
        self.kits.save(kit)
    }

    fn remove(&self, name: &str) -> Result<(), KitStoreError> {
        self.list()?;
        self.kits.remove(name)
    }
}

fn png() -> Vec<u8> {
    include_bytes!("../../../assets/objects/barril.png").to_vec()
}

fn ship() -> InMemoryKitFolder {
    InMemoryKitFolder::new("Navio pirata")
        .with_file("barril.png", png())
        .with_file("texturas/conves.png", png())
}

fn empty_app() -> Element {
    VNode::empty()
}

struct Fixture {
    driver: KitDriver,
    executor: Arc<HeldExecutor>,
    store: Arc<BreakableKitStore>,
    status: Signal<KitImportStatus>,
    catalog: Signal<KitCatalog>,
    revision: Signal<KitRevision>,
    events: UnboundedReceiver<KitJobEvent>,
    _runtime: RuntimeGuard,
    _dom: VirtualDom,
}

impl Fixture {
    fn new(answers: usize, folder: InMemoryKitFolder) -> Self {
        let answers = vec![Some(PathBuf::from("Navio pirata")); answers];
        Self::with(answers, folder, Arc::new(InMemoryObjectStore::default()))
    }

    fn with(
        answers: Vec<Option<PathBuf>>,
        folder: InMemoryKitFolder,
        objects: Arc<dyn ObjectStore + Send + Sync>,
    ) -> Self {
        // O `Signal` só nasce e só é escrito dentro de um runtime do Dioxus.
        let dom = VirtualDom::new(empty_app);
        let runtime = RuntimeGuard::new(dom.runtime());
        let status = dom.in_scope(ScopeId::ROOT, || Signal::new(KitImportStatus::default()));
        let catalog = dom.in_scope(ScopeId::ROOT, || Signal::new(KitCatalog::Ready(vec![])));
        let revision = dom.in_scope(ScopeId::ROOT, || Signal::new(KitRevision::default()));
        let executor = Arc::new(HeldExecutor::default());
        let store = Arc::new(BreakableKitStore::default());
        let ports = KitPorts {
            picker: Arc::new(ScriptedFolderPicker::new(answers)),
            folders: Arc::new(FakeFolderOpener(Arc::new(folder))),
            kits: store.clone(),
            objects,
            textures: Arc::new(InMemoryTextureStore::default()),
            executor: executor.clone(),
        };
        let driver = KitDriver::new(ports, status, catalog, revision);
        let events = lock(&driver.events).take().expect("nobody listens yet");
        Self {
            driver,
            executor,
            store,
            status,
            catalog,
            revision,
            events,
            _runtime: runtime,
            _dom: dom,
        }
    }

    fn status(&self) -> KitImportStatus {
        self.status.peek().clone()
    }

    fn names(&self) -> Vec<String> {
        let catalog = self.catalog.peek();
        catalog.kits().iter().map(|kit| kit.name.clone()).collect()
    }

    /// Roda o que está na fila e devolve o estado depois de cada aviso.
    fn finish_jobs(&mut self) -> Vec<KitImportStatus> {
        self.executor.run_held();
        let mut seen = Vec::new();
        while let Ok(event) = self.events.try_recv() {
            self.driver.apply(event);
            seen.push(self.status());
        }
        seen
    }
}

fn running(done: usize, total: usize) -> KitImportStatus {
    KitImportStatus::Running {
        name: "Navio pirata".to_owned(),
        done,
        total,
    }
}

fn saved(name: &str) -> Kit {
    Kit {
        name: name.to_owned(),
        objects: Vec::new(),
        textures: Vec::new(),
    }
}

#[test]
fn giving_up_on_the_folder_dialog_stays_idle() {
    let objects = Arc::new(InMemoryObjectStore::default());
    let fixture = Fixture::with(vec![None], ship(), objects);
    fixture.driver.start();
    assert_eq!(fixture.status(), KitImportStatus::Idle);
    assert_eq!(fixture.executor.held(), 0);
}

#[test]
fn a_picked_folder_runs_with_the_folder_name_before_anything_is_read() {
    let fixture = Fixture::new(1, ship());
    fixture.driver.start();
    assert_eq!(fixture.status(), running(0, 0));
    assert_eq!(fixture.executor.held(), 1);
}

#[test]
fn each_image_moves_the_count_and_the_end_brings_the_summary() {
    let mut fixture = Fixture::new(1, ship());
    fixture.driver.start();
    let seen = fixture.finish_jobs();
    let summary = KitSummary {
        name: "Navio pirata".to_owned(),
        objects: 1,
        textures: 1,
        ..KitSummary::default()
    };
    let expected = [
        running(0, 2),
        running(1, 2),
        running(2, 2),
        KitImportStatus::Done(summary),
    ];
    assert_eq!(seen, expected);
}

#[test]
fn a_finished_import_rereads_the_catalog_and_bumps_the_revision() {
    let mut fixture = Fixture::new(1, ship());
    fixture.driver.start();
    fixture.finish_jobs();
    assert_eq!(fixture.names(), ["Navio pirata"]);
    assert_eq!(*fixture.revision.peek(), KitRevision::default().next());
}

#[test]
fn a_second_start_while_running_is_ignored() {
    let fixture = Fixture::new(2, ship());
    fixture.driver.start();
    fixture.driver.start();
    assert_eq!(fixture.executor.held(), 1);
}

#[test]
fn cancel_goes_idle_at_once_and_leaves_the_list_alone() {
    let mut fixture = Fixture::new(1, ship());
    fixture.driver.start();
    fixture.driver.cancel();
    assert_eq!(fixture.status(), KitImportStatus::Idle);
    fixture.finish_jobs();
    assert_eq!(fixture.status(), KitImportStatus::Idle);
    assert_eq!(fixture.names(), Vec::<String>::new());
    assert_eq!(*fixture.revision.peek(), KitRevision::default());
}

#[test]
fn a_cancel_that_arrives_after_the_kit_was_saved_still_lists_it() {
    let mut fixture = Fixture::new(1, ship());
    fixture.driver.start();
    fixture.executor.run_held();
    fixture.driver.cancel();
    fixture.finish_jobs();
    assert_eq!(fixture.status(), KitImportStatus::Idle);
    assert_eq!(fixture.names(), ["Navio pirata"]);
}

#[test]
fn a_cancelled_job_does_not_speak_for_the_next_one() {
    let mut fixture = Fixture::new(2, ship());
    fixture.driver.start();
    fixture.driver.cancel();
    fixture.driver.start();
    let seen = fixture.finish_jobs();
    let failed = |status: &KitImportStatus| matches!(status, KitImportStatus::Failed(_));
    assert!(!seen.iter().any(failed), "{seen:?}");
    assert!(matches!(fixture.status(), KitImportStatus::Done(_)));
}

#[test]
fn a_folder_without_images_fails_and_dismiss_clears_it() {
    let mut fixture = Fixture::new(1, InMemoryKitFolder::new("Notas"));
    fixture.driver.start();
    fixture.finish_jobs();
    let folder = "Notas".to_owned();
    let failure = KitFailure::Import(KitImportError::NoImages { folder });
    assert_eq!(fixture.status(), KitImportStatus::Failed(failure));
    fixture.driver.dismiss();
    assert_eq!(fixture.status(), KitImportStatus::Idle);
}

#[test]
fn dismiss_while_running_does_nothing() {
    let fixture = Fixture::new(1, ship());
    fixture.driver.start();
    fixture.driver.dismiss();
    assert_eq!(fixture.status(), running(0, 0));
}

#[test]
fn a_worker_that_panics_fails_instead_of_running_forever() {
    let answers = vec![Some(PathBuf::from("Navio pirata"))];
    let mut fixture = Fixture::with(answers, ship(), Arc::new(PanickingObjectStore));
    fixture.driver.start();
    fixture.finish_jobs();
    let interrupted = KitImportStatus::Failed(KitFailure::Interrupted);
    assert_eq!(fixture.status(), interrupted);
}

#[test]
fn remove_rereads_the_list_without_the_kit() {
    let fixture = Fixture::new(0, ship());
    fixture.store.save(saved("Gelo")).expect("saves");
    fixture.store.save(saved("Navio pirata")).expect("saves");
    fixture.driver.retry();
    assert_eq!(fixture.names(), ["Gelo", "Navio pirata"]);
    fixture.driver.remove("Gelo").expect("removes");
    assert_eq!(fixture.names(), ["Navio pirata"]);
    let twice = KitRevision::default().next().next();
    assert_eq!(*fixture.revision.peek(), twice);
}

#[test]
fn a_corrupt_index_makes_the_catalog_unreadable_and_retry_rereads_it() {
    let fixture = Fixture::new(0, ship());
    fixture.store.save(saved("Gelo")).expect("saves");
    fixture.store.broken.store(true, Ordering::SeqCst);
    fixture.driver.retry();
    assert_eq!(*fixture.catalog.peek(), KitCatalog::Unreadable);
    fixture.store.broken.store(false, Ordering::SeqCst);
    fixture.driver.retry();
    assert_eq!(fixture.names(), ["Gelo"]);
}

#[test]
fn a_remove_the_index_refuses_is_returned_and_shows_the_catalog_unreadable() {
    let fixture = Fixture::new(0, ship());
    fixture.store.broken.store(true, Ordering::SeqCst);
    let refused = fixture.driver.remove("Gelo");
    assert!(matches!(refused, Err(KitStoreError::CorruptIndex { .. })));
    assert_eq!(*fixture.catalog.peek(), KitCatalog::Unreadable);
}

#[test]
fn an_import_that_finds_the_index_corrupt_makes_the_catalog_unreadable() {
    let mut fixture = Fixture::new(1, ship());
    fixture.store.broken.store(true, Ordering::SeqCst);
    fixture.driver.start();
    fixture.finish_jobs();
    let index =
        |failure: &KitFailure| matches!(failure, KitFailure::Import(KitImportError::Index(_)));
    assert!(matches!(&fixture.status(), KitImportStatus::Failed(failure) if index(failure)));
    assert_eq!(*fixture.catalog.peek(), KitCatalog::Unreadable);
}

#[test]
fn the_catalog_read_tells_a_corrupt_index_from_an_empty_one() {
    let store = BreakableKitStore::default();
    store.save(saved("Gelo")).expect("saves");
    assert_eq!(
        KitCatalog::read(&store),
        KitCatalog::Ready(vec![saved("Gelo")])
    );
    store.broken.store(true, Ordering::SeqCst);
    assert_eq!(KitCatalog::read(&store), KitCatalog::Unreadable);
}

#[test]
fn a_folder_without_a_name_runs_as_kit() {
    let fixture = Fixture::new(1, InMemoryKitFolder::new(""));
    fixture.driver.start();
    let name = "Kit".to_owned();
    let expected = KitImportStatus::Running {
        name,
        done: 0,
        total: 0,
    };
    assert_eq!(fixture.status(), expected);
}

#[test]
fn the_listening_loop_takes_the_news_to_the_state() {
    let mut fixture = Fixture::new(1, ship());
    // Devolve o canal que a fábrica tomou para si.
    let events = std::mem::replace(&mut fixture.events, unbounded_channel().1);
    *lock(&fixture.driver.events) = Some(events);
    fixture.driver.start();
    fixture.executor.run_held();
    let mut listening = pin!(fixture.driver.run());
    let mut context = Context::from_waker(Waker::noop());
    assert!(listening.as_mut().poll(&mut context).is_pending());
    assert!(matches!(fixture.status(), KitImportStatus::Done(_)));
}
