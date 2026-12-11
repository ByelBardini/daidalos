use std::future::Future;
use std::pin::pin;
use std::time::Duration;

use daidalos_api::library::UnixMillis;
use daidalos_api::maps::{MapPreview, MapSummary};
use daidalos_core::commands::EditCommand;
use daidalos_core::document::{DocumentName, LayerId, MapDocument};
use daidalos_core::library::MapName;
use dioxus::core::{RuntimeGuard, ScopeId, VNode, VirtualDom};
use dioxus::prelude::Element;

use super::*;
use crate::test_support::{LibraryCall, ScriptedLibraryRepository};

struct DriverFixture {
    driver: MapSaveDriver,
    repository: Arc<ScriptedLibraryRepository>,
    editing: Signal<Option<MapEditing>>,
    autosave: Signal<MapAutosave>,
    _runtime: RuntimeGuard,
    _dom: VirtualDom,
}

fn empty_app() -> Element {
    VNode::empty()
}

fn crypt() -> MapDocument {
    MapDocument::new(DocumentName::new("Cripta").unwrap())
}

/// O resumo que o repositório devolve depois de salvar, com `doc_version`.
fn saved_as(doc_version: u64) -> MapSummary {
    let name = MapName::new("Cripta").unwrap();
    MapSummary {
        id: MapId::new("m1"),
        preview: MapPreview::of(&crypt()),
        name,
        folder_id: None,
        doc_version,
        created_at: UnixMillis::new(0),
        updated_at: UnixMillis::new(0),
        tags: Vec::new(),
    }
}

impl DriverFixture {
    /// A cripta `m1` aberta na versão 3, sem mudança.
    fn new(repository: ScriptedLibraryRepository) -> Self {
        // O `Signal` só nasce e só é escrito dentro de um runtime do Dioxus.
        let dom = VirtualDom::new(empty_app);
        let runtime = RuntimeGuard::new(dom.runtime());
        let editing = dom.in_scope(ScopeId::ROOT, || {
            Signal::new(Some(MapEditing::new(crypt())))
        });
        let autosave = dom.in_scope(ScopeId::ROOT, || Signal::new(MapAutosave::new(3, 0)));
        let map = dom.in_scope(ScopeId::ROOT, || Signal::new(MapId::new("m1")));
        let repository = Arc::new(repository);
        let target = MapSaveTarget {
            map,
            editing,
            autosave,
        };
        Self {
            driver: MapSaveDriver::new(repository.clone(), target),
            repository,
            editing,
            autosave,
            _runtime: runtime,
            _dom: dom,
        }
    }

    /// Uma mudança no documento (trava ou destrava a camada "Chão").
    fn edit(&self) {
        let mut editing = self.editing;
        let mut guard = editing.write();
        let state = guard.as_mut().unwrap();
        let locked = state.document().layer(LayerId::FIRST).unwrap().locked();
        let command = EditCommand::SetLayerLocked {
            id: LayerId::FIRST,
            locked: !locked,
        };
        state.execute(command).unwrap();
        drop(guard);
        self.driver.edited();
    }

    fn status(&self) -> SaveStatus {
        self.autosave.peek().status()
    }

    fn saves(&self) -> Vec<LibraryCall> {
        self.repository.calls()
    }

    /// Roda o laço enquanto `script` roda; o laço para quando ele termina.
    async fn run_while(&self, script: impl Future<Output = ()>) {
        tokio::select! {
            () = self.driver.run() => {}
            () = script => {}
        }
    }
}

fn save_call(doc_version: u64) -> LibraryCall {
    LibraryCall::SaveMapDocument(MapId::new("m1"), doc_version)
}

async fn wait(seconds: u64) {
    tokio::time::sleep(Duration::from_secs(seconds)).await;
}

#[tokio::test(start_paused = true)]
async fn two_edits_a_second_apart_make_one_save_of_the_last_revision() {
    let fixture = DriverFixture::new(
        ScriptedLibraryRepository::default().with_save_map_document(Ok(saved_as(4))),
    );
    fixture
        .run_while(async {
            fixture.edit();
            wait(1).await;
            fixture.edit();
            wait(10).await;
        })
        .await;
    assert_eq!(fixture.saves(), vec![save_call(3)]);
    assert_eq!(fixture.status(), SaveStatus::Saved);
    assert_eq!(fixture.autosave.peek().latest_revision(), 2);
    assert!(fixture.autosave.peek().is_clean());
}

#[tokio::test(start_paused = true)]
async fn nothing_is_sent_before_two_seconds_without_edits() {
    let fixture = DriverFixture::new(
        ScriptedLibraryRepository::default().with_save_map_document(Ok(saved_as(4))),
    );
    fixture
        .run_while(async {
            fixture.edit();
            tokio::time::sleep(Duration::from_millis(1900)).await;
        })
        .await;
    assert_eq!(fixture.saves(), Vec::new());
    assert_eq!(fixture.status(), SaveStatus::Pending);
}

#[tokio::test(start_paused = true)]
async fn the_next_save_sends_the_doc_version_the_library_answered() {
    let repository = ScriptedLibraryRepository::default()
        .with_save_map_document(Ok(saved_as(4)))
        .with_save_map_document(Ok(saved_as(5)));
    let fixture = DriverFixture::new(repository);
    fixture
        .run_while(async {
            fixture.edit();
            wait(5).await;
            fixture.edit();
            wait(5).await;
        })
        .await;
    assert_eq!(fixture.saves(), vec![save_call(3), save_call(4)]);
    assert_eq!(fixture.autosave.peek().doc_version(), 5);
}

#[tokio::test(start_paused = true)]
async fn a_save_the_disk_refuses_is_tried_again_five_seconds_later() {
    let repository = ScriptedLibraryRepository::default()
        .with_save_map_document(Err(LibraryFailure::Storage))
        .with_save_map_document(Ok(saved_as(4)));
    let fixture = DriverFixture::new(repository);
    fixture
        .run_while(async {
            fixture.edit();
            wait(3).await;
            assert!(matches!(fixture.status(), SaveStatus::Failed { .. }));
            wait(5).await;
        })
        .await;
    assert_eq!(fixture.saves(), vec![save_call(3), save_call(3)]);
    assert_eq!(fixture.status(), SaveStatus::Saved);
}

#[tokio::test(start_paused = true)]
async fn retry_now_saves_without_waiting_the_backoff() {
    let repository = ScriptedLibraryRepository::default()
        .with_save_map_document(Err(LibraryFailure::Unexpected))
        .with_save_map_document(Ok(saved_as(4)));
    let fixture = DriverFixture::new(repository);
    fixture
        .run_while(async {
            fixture.edit();
            wait(3).await;
            fixture.driver.retry_now();
            wait(1).await;
        })
        .await;
    assert_eq!(fixture.saves().len(), 2);
    assert_eq!(fixture.status(), SaveStatus::Saved);
}

#[tokio::test(start_paused = true)]
async fn flush_saves_a_pending_change_at_once_and_says_it_is_saved() {
    let fixture = DriverFixture::new(
        ScriptedLibraryRepository::default().with_save_map_document(Ok(saved_as(4))),
    );
    fixture.edit();
    let started = tokio::time::Instant::now();
    assert!(fixture.driver.flush().await);
    assert_eq!(started.elapsed(), Duration::ZERO);
    assert_eq!(fixture.saves(), vec![save_call(3)]);
}

#[tokio::test(start_paused = true)]
async fn flush_says_no_when_the_save_fails() {
    let repository =
        ScriptedLibraryRepository::default().with_save_map_document(Err(LibraryFailure::Storage));
    let fixture = DriverFixture::new(repository);
    fixture.edit();
    assert!(!fixture.driver.flush().await);
}

#[tokio::test(start_paused = true)]
async fn flush_without_changes_sends_nothing() {
    let fixture = DriverFixture::new(ScriptedLibraryRepository::default());
    assert!(fixture.driver.flush().await);
    assert_eq!(fixture.saves(), Vec::new());
}

/// Como o event loop do `dioxus-desktop`: dentro de um `block_on` de um
/// runtime de várias threads, sem ninguém rodando o `VirtualDom`.
#[tokio::test(flavor = "multi_thread")]
async fn closing_writes_the_pending_change_before_it_answers() {
    let fixture = DriverFixture::new(
        ScriptedLibraryRepository::default().with_save_map_document(Ok(saved_as(4))),
    );
    fixture.edit();
    assert!(fixture.driver.flush_blocking());
    assert_eq!(fixture.saves(), vec![save_call(3)]);
    assert_eq!(fixture.status(), SaveStatus::Saved);
}

// Regression: o `flush` esperava o aviso do laço do autosave, que não anda
// enquanto o fechamento segura a thread da janela (2026-12-10).
#[tokio::test(flavor = "multi_thread")]
async fn closing_during_a_save_finishes_it_without_the_autosave_loop() {
    let (open, gate) = tokio::sync::oneshot::channel();
    let repository = ScriptedLibraryRepository::default()
        .with_save_map_document(Ok(saved_as(4)))
        .holding_next_save(gate);
    let fixture = DriverFixture::new(repository);
    fixture.edit();
    fixture.driver.retry_now();
    let mut stalled = pin!(fixture.driver.run());
    poll_once(stalled.as_mut()).await;
    assert_eq!(fixture.status(), SaveStatus::Saving);
    open.send(()).unwrap();
    assert!(fixture.driver.flush_blocking());
    assert_eq!(fixture.saves(), vec![save_call(3)]);
    assert_eq!(fixture.autosave.peek().doc_version(), 4);
}

async fn poll_once(future: std::pin::Pin<&mut impl Future<Output = ()>>) {
    let mut future = future;
    std::future::poll_fn(|context| {
        let _ = future.as_mut().poll(context);
        std::task::Poll::Ready(())
    })
    .await;
}
