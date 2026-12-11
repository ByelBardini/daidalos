//! Executa a máquina da atualização ([`AppUpdate`]) contra o `UpdateSource` e
//! publica cada estado no `Signal<AppUpdate>` que o aviso lê.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use dioxus::prelude::{ReadableExt, Signal, WritableExt};
use tokio::sync::mpsc::unbounded_channel;
use tracing::warn;

use super::update::AppUpdate;
use crate::services::{UpdateFailure, UpdateSource};

/// Dono da atualização enquanto o app vive. Clonar divide o mesmo estado e o
/// mesmo instalador baixado.
///
/// O futuro de [`UpdateDriver::download`] tem de rodar numa tarefa que
/// sobreviva à troca de tela, senão o estado fica em "baixando".
///
/// # Examples
///
/// ```no_run
/// use std::sync::Arc;
/// use daidalos_app::services::UpdateSource;
/// use daidalos_app::state::{AppUpdate, UpdateDriver};
/// use dioxus::prelude::Signal;
///
/// async fn look_for_updates(source: Arc<dyn UpdateSource>) {
///     let driver = UpdateDriver::new(source, Signal::new(AppUpdate::default()));
///     driver.check().await;
/// }
/// ```
#[derive(Clone)]
pub struct UpdateDriver {
    source: Arc<dyn UpdateSource>,
    state: Signal<AppUpdate>,
    package: Arc<Mutex<Option<Vec<u8>>>>,
}

impl UpdateDriver {
    /// Liga a porta ao `Signal` do estado.
    ///
    /// # Examples
    ///
    /// Ver [`UpdateDriver`].
    #[must_use]
    pub fn new(source: Arc<dyn UpdateSource>, state: Signal<AppUpdate>) -> Self {
        Self {
            source,
            state,
            package: Arc::default(),
        }
    }

    /// A checagem de quando o app abre. Falhar não muda nada na tela.
    pub async fn check(&self) {
        match self.source.check().await {
            Ok(found) => self.apply(|update| update.on_found(found)),
            Err(failure) => log_failure(&failure),
        }
    }

    /// "Atualizar agora" e "Tentar de novo": baixa, publicando o progresso.
    /// Não instala.
    pub async fn download(&self) {
        if !self.current().can_download() {
            return;
        }
        self.apply(AppUpdate::start_download);
        let (sender, mut received) = unbounded_channel();
        let progress = async {
            while let Some(chunk) = received.recv().await {
                self.apply(|update| update.on_chunk(chunk));
            }
        };
        let (downloaded, ()) = tokio::join!(self.source.download(sender), progress);
        let succeeded = self.keep_package(downloaded);
        self.apply(|update| update.on_download_end(succeeded));
    }

    /// "Depois".
    pub fn postpone(&self) {
        self.apply(AppUpdate::postpone);
    }

    /// Roda o instalador já baixado. No app de verdade o processo **encerra**:
    /// chamar só sem gravação em andamento.
    pub async fn install(&self) {
        if !matches!(self.current(), AppUpdate::Downloaded(_)) {
            return;
        }
        let Some(package) = self.package().take() else {
            return;
        };
        self.apply(AppUpdate::start_install);
        if let Err(failure) = self.source.install(package).await {
            log_failure(&failure);
            self.apply(AppUpdate::on_install_failed);
        }
    }

    fn keep_package(&self, downloaded: Result<Vec<u8>, UpdateFailure>) -> bool {
        match downloaded {
            Ok(package) => {
                *self.package() = Some(package);
                true
            }
            Err(failure) => {
                log_failure(&failure);
                false
            }
        }
    }

    fn package(&self) -> MutexGuard<'_, Option<Vec<u8>>> {
        self.package.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn current(&self) -> AppUpdate {
        self.state.peek().clone()
    }

    fn apply(&self, change: impl FnOnce(AppUpdate) -> AppUpdate) {
        let next = change(self.current());
        let mut state = self.state;
        state.set(next);
    }
}

/// Fora das funções com `match` por causa da `cognitive_complexity` do
/// `tracing`.
fn log_failure(failure: &UpdateFailure) {
    warn!(error = %failure, "app update did not go through");
}

#[cfg(test)]
mod tests {
    use std::future::{Future, poll_fn};
    use std::pin::pin;
    use std::task::Poll;

    use dioxus::core::{RuntimeGuard, ScopeId, VNode, VirtualDom};
    use dioxus::prelude::Element;
    use tokio::sync::mpsc::UnboundedSender;

    use super::*;
    use crate::i18n::recording::RecordingSubscriber;
    use crate::services::{DownloadChunk, ScriptedUpdateSource, UpdateFuture, UpdateVersion};

    fn empty_app() -> Element {
        VNode::empty()
    }

    fn version() -> UpdateVersion {
        UpdateVersion::new("0.2.0")
    }

    fn chunk(bytes: u64) -> DownloadChunk {
        DownloadChunk {
            bytes,
            total: Some(200),
        }
    }

    struct Fixture {
        driver: UpdateDriver,
        state: Signal<AppUpdate>,
        _runtime: RuntimeGuard,
        _dom: VirtualDom,
    }

    impl Fixture {
        fn new(source: Arc<dyn UpdateSource>) -> Self {
            // O `Signal` só nasce e só é escrito dentro de um runtime do Dioxus.
            let dom = VirtualDom::new(empty_app);
            let runtime = RuntimeGuard::new(dom.runtime());
            let state = dom.in_scope(ScopeId::ROOT, || Signal::new(AppUpdate::default()));
            Self {
                driver: UpdateDriver::new(source, state),
                state,
                _runtime: runtime,
                _dom: dom,
            }
        }

        fn state(&self) -> AppUpdate {
            self.state.peek().clone()
        }
    }

    /// Checado: há a 0.2.0.
    async fn announced(source: ScriptedUpdateSource) -> (Fixture, Arc<ScriptedUpdateSource>) {
        let source = Arc::new(source);
        let fixture = Fixture::new(source.clone());
        fixture.driver.check().await;
        (fixture, source)
    }

    fn newer() -> ScriptedUpdateSource {
        ScriptedUpdateSource::default().announcing("0.2.0")
    }

    /// Manda os pedaços e nunca termina: para ver o meio do download.
    struct StalledUpdateSource;

    impl UpdateSource for StalledUpdateSource {
        fn check(&self) -> UpdateFuture<'_, Option<UpdateVersion>> {
            Box::pin(async { Ok(Some(version())) })
        }

        fn download(&self, chunks: UnboundedSender<DownloadChunk>) -> UpdateFuture<'_, Vec<u8>> {
            Box::pin(async move {
                chunks.send(chunk(50)).unwrap();
                chunks.send(chunk(34)).unwrap();
                std::future::pending().await
            })
        }

        fn install(&self, _package: Vec<u8>) -> UpdateFuture<'_, ()> {
            Box::pin(async { Ok(()) })
        }
    }

    #[tokio::test]
    async fn newer_version_is_announced() {
        let (fixture, _) = announced(newer()).await;
        assert_eq!(fixture.state(), AppUpdate::Available(version()));
    }

    #[test]
    fn offline_check_stays_idle_and_only_warns() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let (state, events) = RecordingSubscriber::capture(|| {
            let source = ScriptedUpdateSource::default().failing_check();
            runtime.block_on(announced(source)).0.state()
        });
        assert_eq!(state, AppUpdate::Idle);
        let warned = format!("{events:?}");
        assert!(warned.contains("offline"), "{warned}");
    }

    #[tokio::test]
    async fn chunks_reach_the_state_while_downloading() {
        let fixture = Fixture::new(Arc::new(StalledUpdateSource));
        fixture.driver.check().await;
        let mut download = pin!(fixture.driver.download());
        poll_fn(|context| {
            assert!(download.as_mut().poll(context).is_pending());
            Poll::Ready(())
        })
        .await;
        assert_eq!(fixture.state().percent(), Some(42));
    }

    #[tokio::test]
    async fn downloaded_update_installs_only_when_asked() {
        let source = newer().delivering(&[chunk(200)], b"exe").installing();
        let (fixture, source) = announced(source).await;
        fixture.driver.download().await;
        assert_eq!(fixture.state(), AppUpdate::Downloaded(version()));
        assert_eq!(source.installed(), Vec::<Vec<u8>>::new());
        fixture.driver.install().await;
        assert_eq!(fixture.state(), AppUpdate::Installing(version()));
        assert_eq!(source.installed(), vec![b"exe".to_vec()]);
    }

    #[tokio::test]
    async fn install_without_a_download_does_not_run_the_installer() {
        let (fixture, source) = announced(newer().installing()).await;
        fixture.driver.install().await;
        assert_eq!(fixture.state(), AppUpdate::Available(version()));
        assert_eq!(source.installed(), Vec::<Vec<u8>>::new());
    }

    #[tokio::test]
    async fn refused_signature_fails_and_try_again_downloads_again() {
        let source = newer()
            .failing_download(&[chunk(200)], "signature does not match")
            .delivering(&[chunk(200)], b"exe");
        let (fixture, _) = announced(source).await;
        fixture.driver.download().await;
        assert_eq!(fixture.state(), AppUpdate::Failed(version()));
        fixture.driver.download().await;
        assert_eq!(fixture.state(), AppUpdate::Downloaded(version()));
    }

    #[tokio::test]
    async fn installer_that_does_not_run_fails_the_update() {
        let source = newer().delivering(&[], b"exe").failing_install();
        let (fixture, _) = announced(source).await;
        fixture.driver.download().await;
        fixture.driver.install().await;
        assert_eq!(fixture.state(), AppUpdate::Failed(version()));
    }

    #[tokio::test]
    async fn later_postpones_and_a_new_check_does_not_bring_it_back() {
        let source = newer().announcing("0.2.0");
        let (fixture, source) = announced(source).await;
        fixture.driver.postpone();
        fixture.driver.check().await;
        assert_eq!(fixture.state(), AppUpdate::Postponed(version()));
        assert_eq!(source.checked(), 2);
    }

    #[tokio::test]
    async fn download_without_an_announced_version_does_nothing() {
        let fixture = Fixture::new(Arc::new(ScriptedUpdateSource::default()));
        fixture.driver.download().await;
        assert_eq!(fixture.state(), AppUpdate::Idle);
    }
}
