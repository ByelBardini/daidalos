//! O app roteado dos testes: o `Router::<Route>` de verdade sobre um
//! `MemoryHistory`, com a biblioteca e o relógio no contexto como o
//! `LibraryBoot` os põe, mas pelos fakes e sem abrir banco.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use daidalos_api::library::UnixMillis;
use dioxus::core::{NoOpMutations, ScopeId};
use dioxus::history::{History, MemoryHistory};
use dioxus::prelude::*;

use super::Route;
use crate::i18n::Translator;
use crate::services::{LibraryRepository, WallClock};
use crate::state::{LibraryDriver, LibraryPlace, LibraryView};
use crate::test_support::{FixedWallClock, ScriptedLibraryRepository};

/// 2026-01-01T00:00:00Z.
const START_OF_2026: i64 = 1_767_225_600_000;

/// O app montado e o que o teste mexe ou confere de fora.
pub(crate) struct RoutedApp {
    pub(crate) dom: VirtualDom,
    pub(crate) view: Signal<LibraryView>,
    history: Rc<MemoryHistory>,
}

impl RoutedApp {
    /// O app em `path`; ainda sem montar (o teste pode pôr uma vista na
    /// biblioteca antes).
    pub(crate) fn at(path: Route, library: Arc<ScriptedLibraryRepository>) -> Self {
        let dom = VirtualDom::new(|| rsx! { Router::<Route> {} });
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        let history = Rc::new(MemoryHistory::with_initial_path(path));
        let shared: Rc<dyn History> = history.clone();
        dom.provide_root_context(shared);
        let view = dom.in_scope(ScopeId::ROOT, || Signal::new(LibraryView::default()));
        let repository: Arc<dyn LibraryRepository> = library;
        dom.provide_root_context(view);
        dom.provide_root_context(LibraryDriver::new(Arc::clone(&repository), view));
        dom.provide_root_context(repository);
        let clock: Arc<dyn WallClock> =
            Arc::new(FixedWallClock::at(UnixMillis::new(START_OF_2026)));
        dom.provide_root_context(clock);
        Self { dom, view, history }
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

    /// A rota atual, como o histórico a guarda.
    pub(crate) fn route(&self) -> String {
        self.history.current_route()
    }
}
