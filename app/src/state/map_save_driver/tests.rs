use std::future::Future;
use std::time::Duration;

use daidalos_api::auth::{SessionUser, UserRole};
use daidalos_api::library::UnixMillis;
use daidalos_api::maps::MapPreview;
use daidalos_core::commands::EditCommand;
use daidalos_core::document::{DocumentName, LayerId, MapDocument};
use daidalos_core::library::MapName;
use dioxus::core::{RuntimeGuard, ScopeId, VNode, VirtualDom};
use dioxus::prelude::Element;

use super::*;
use crate::services::{CredentialStore, SessionToken};
use crate::state::{FailReason, SessionPhase, SignedOutNotice};
use crate::test_support::{
    InMemoryCredentialStore, LibraryCall, ScriptedAuthApi, ScriptedLibraryRepository,
};

struct DriverFixture {
    driver: MapSaveDriver,
    repository: Arc<ScriptedLibraryRepository>,
    phase: Signal<SessionPhase>,
    editing: Signal<Option<MapEditing>>,
    autosave: Signal<MapAutosave>,
    _runtime: RuntimeGuard,
    _dom: VirtualDom,
}

fn empty_app() -> Element {
    VNode::empty()
}

fn token() -> SessionToken {
    SessionToken::new("guardado")
}

fn signed_in() -> SessionPhase {
    SessionPhase::SignedIn {
        user: SessionUser {
            id: String::from("1"),
            username: String::from("mestre"),
            role: UserRole::Admin,
        },
        token: token(),
        remember: true,
    }
}

fn crypt() -> MapDocument {
    MapDocument::new(DocumentName::new("Cripta").unwrap())
}

/// O resumo que o server devolve depois de salvar, com `doc_version`.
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
        let phase = dom.in_scope(ScopeId::ROOT, || Signal::new(signed_in()));
        let editing = dom.in_scope(ScopeId::ROOT, || {
            Signal::new(Some(MapEditing::new(crypt())))
        });
        let autosave = dom.in_scope(ScopeId::ROOT, || Signal::new(MapAutosave::new(3, 0)));
        let map = dom.in_scope(ScopeId::ROOT, || Signal::new(MapId::new("m1")));
        let store = Arc::new(InMemoryCredentialStore::default());
        store.save(&token()).unwrap();
        let session = SessionDriver::new(Arc::new(ScriptedAuthApi::default()), store, phase);
        let repository = Arc::new(repository);
        let ports = MapSavePorts {
            repository: repository.clone(),
            session,
        };
        let target = MapSaveTarget {
            map,
            editing,
            autosave,
        };
        Self {
            driver: MapSaveDriver::new(ports, target),
            repository,
            phase,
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
async fn the_next_save_sends_the_doc_version_the_server_answered() {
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
async fn offline_tries_again_by_itself_five_seconds_later() {
    let repository = ScriptedLibraryRepository::default()
        .with_save_map_document(Err(LibraryFailure::Offline))
        .with_save_map_document(Ok(saved_as(4)));
    let fixture = DriverFixture::new(repository);
    fixture
        .run_while(async {
            fixture.edit();
            wait(3).await;
            assert!(matches!(
                fixture.status(),
                SaveStatus::Failed {
                    reason: FailReason::Offline,
                    ..
                }
            ));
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
async fn a_refused_token_ends_the_session() {
    let repository = ScriptedLibraryRepository::default()
        .with_save_map_document(Err(LibraryFailure::Unauthenticated));
    let fixture = DriverFixture::new(repository);
    fixture
        .run_while(async {
            fixture.edit();
            wait(3).await;
        })
        .await;
    assert_eq!(
        *fixture.phase.peek(),
        SessionPhase::SignedOut {
            notice: Some(SignedOutNotice::SessionEnded)
        }
    );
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
        ScriptedLibraryRepository::default().with_save_map_document(Err(LibraryFailure::Offline));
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
