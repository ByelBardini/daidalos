//! O olho no que outro processo grava (o MCP): lê o selo do
//! `LibraryRepository` a cada [`WATCH_INTERVAL`] e diz quando ele mudou.

use std::sync::Arc;
use std::time::Duration;

use dioxus::prelude::Signal;

use crate::services::LibraryRepository;

/// De quanto em quanto tempo o selo é lido: o que foi gravado por fora aparece
/// em até 2 s.
pub(crate) const WATCH_INTERVAL: Duration = Duration::from_secs(1);

/// Sobe a cada gravação de fora percebida; as telas o leem do contexto.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct ExternalChanges(pub(crate) Signal<u64>);

/// O último selo visto.
pub(crate) struct LibraryWatch {
    repository: Arc<dyn LibraryRepository>,
    seen: Option<u64>,
}

impl LibraryWatch {
    pub(crate) fn new(repository: Arc<dyn LibraryRepository>) -> Self {
        Self {
            repository,
            seen: None,
        }
    }

    /// Lê o selo; `true` quando mudou desde a leitura anterior. A primeira só
    /// o guarda, e a que falha não conta.
    pub(crate) async fn changed(&mut self) -> bool {
        let Ok(stamp) = self.repository.change_stamp().await else {
            return false;
        };
        self.seen.replace(stamp).is_some_and(|seen| seen != stamp)
    }

    /// Lê o selo a cada [`WATCH_INTERVAL`] e chama `on_change` a cada mudança.
    /// Não termina; a tarefa morre com a biblioteca aberta.
    pub(crate) async fn run(mut self, mut on_change: impl AsyncFnMut()) {
        loop {
            if self.changed().await {
                on_change().await;
            }
            tokio::time::sleep(WATCH_INTERVAL).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::ScriptedLibraryRepository;

    fn watched() -> (Arc<ScriptedLibraryRepository>, LibraryWatch) {
        let library = Arc::new(ScriptedLibraryRepository::default());
        let watch = LibraryWatch::new(library.clone());
        (library, watch)
    }

    #[tokio::test]
    async fn the_first_reading_is_not_a_change() {
        let (library, mut watch) = watched();
        library.set_change_stamp(7);
        assert!(!watch.changed().await);
        assert!(!watch.changed().await);
    }

    #[tokio::test]
    async fn a_new_stamp_is_a_change_only_once() {
        let (library, mut watch) = watched();
        assert!(!watch.changed().await);
        library.set_change_stamp(2);
        assert!(watch.changed().await);
        assert!(!watch.changed().await);
    }
}
