//! O app roteado dos testes: o `Router::<Route>` de verdade sobre um
//! `MemoryHistory`, com a sessão, a biblioteca e o relógio no contexto como o
//! `use_session_root` os põe, mas pelos fakes e sem disparar a abertura.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use daidalos_api::auth::{SessionUser, UserRole};
use daidalos_api::library::UnixMillis;
use dioxus::core::{NoOpMutations, ScopeId};
use dioxus::history::{History, MemoryHistory};
use dioxus::prelude::*;

use super::Route;
use crate::i18n::Translator;
use crate::services::{LibraryRepository, SessionToken, WallClock};
use crate::state::{LibraryDriver, LibraryPlace, LibraryView, SessionDriver, SessionPhase};
use crate::test_support::{
    FixedWallClock, InMemoryCredentialStore, ScriptedAuthApi, ScriptedLibraryRepository,
};

/// 2026-01-01T00:00:00Z.
const START_OF_2026: i64 = 1_767_225_600_000;

/// O app montado e o que o teste mexe ou confere de fora.
pub(crate) struct RoutedApp {
    pub(crate) dom: VirtualDom,
    pub(crate) phase: Signal<SessionPhase>,
    pub(crate) view: Signal<LibraryView>,
    history: Rc<MemoryHistory>,
}

impl RoutedApp {
    /// O app em `path` com a fase `start`; ainda sem montar (o teste pode pôr
    /// uma vista na biblioteca antes).
    pub(crate) fn at(
        path: Route,
        start: SessionPhase,
        library: Arc<ScriptedLibraryRepository>,
    ) -> Self {
        let dom = VirtualDom::new(|| rsx! { Router::<Route> {} });
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        let history = Rc::new(MemoryHistory::with_initial_path(path));
        let shared: Rc<dyn History> = history.clone();
        dom.provide_root_context(shared);
        let phase = dom.in_scope(ScopeId::ROOT, || Signal::new(start));
        let view = dom.in_scope(ScopeId::ROOT, || Signal::new(LibraryView::default()));
        let session = session_driver(phase);
        let repository: Arc<dyn LibraryRepository> = library;
        dom.provide_root_context(phase);
        dom.provide_root_context(session.clone());
        dom.provide_root_context(view);
        dom.provide_root_context(LibraryDriver::new(Arc::clone(&repository), session, view));
        dom.provide_root_context(repository);
        let clock: Arc<dyn WallClock> =
            Arc::new(FixedWallClock::at(UnixMillis::new(START_OF_2026)));
        dom.provide_root_context(clock);
        Self {
            dom,
            phase,
            view,
            history,
        }
    }

    /// Monta e devolve o HTML da primeira pintura (antes de qualquer tarefa).
    pub(crate) fn mount(&mut self) -> String {
        self.dom.rebuild_in_place();
        dioxus_ssr::render(&self.dom)
    }

    /// Roda as tarefas e os efeitos (leituras, trocas de rota) até parar.
    pub(crate) async fn settle(&mut self) -> String {
        for _ in 0..6 {
            let _ = tokio::time::timeout(Duration::from_millis(20), self.dom.wait_for_work()).await;
            self.dom.render_immediate(&mut NoOpMutations);
        }
        dioxus_ssr::render(&self.dom)
    }

    /// Põe `view` na biblioteca, como se ela já tivesse sido lida.
    pub(crate) fn hold_view(&self, view: LibraryView) {
        let mut held = self.view;
        self.dom.in_runtime(|| held.set(view));
    }

    /// O lugar aberto na biblioteca.
    pub(crate) fn place(&self) -> LibraryPlace {
        self.dom.in_runtime(|| self.view.peek().place.clone())
    }

    /// A fase da sessão.
    pub(crate) fn session_phase(&self) -> SessionPhase {
        self.dom.in_runtime(|| self.phase.peek().clone())
    }

    /// A rota atual, como o histórico a guarda.
    pub(crate) fn route(&self) -> String {
        self.history.current_route()
    }
}

fn session_driver(phase: Signal<SessionPhase>) -> SessionDriver {
    let api = Arc::new(ScriptedAuthApi::default());
    let store = Arc::new(InMemoryCredentialStore::default());
    SessionDriver::new(api, store, phase)
}

/// A sessão aberta de `username`.
pub(crate) fn signed_in_as(username: &str) -> SessionPhase {
    SessionPhase::SignedIn {
        user: SessionUser {
            id: "0190f5c2-0000-7000-8000-000000000001".to_owned(),
            username: username.to_owned(),
            role: UserRole::User,
        },
        token: SessionToken::new("a".repeat(64)),
        remember: true,
    }
}
