//! A composição da atualização no app: o estado e o driver vivem acima das
//! rotas, a checagem roda uma vez ao abrir, e a instalação só é pedida com a
//! biblioteca na tela e sem gravação em andamento.

use std::future::Future;
use std::sync::Arc;

use dioxus::prelude::*;

use crate::services::UpdateSource;
use crate::state::{AppUpdate, UpdateDriver};

/// O que o aviso e a biblioteca pedem à atualização. Cada pedido roda numa
/// tarefa do [`UpdateHost`], que a troca de tela não derruba.
///
/// # Examples
///
/// ```
/// use daidalos_app::routes::library::UpdateActions;
///
/// fn later(actions: UpdateActions) {
///     actions.postpone.call(());
/// }
/// # let _ = later;
/// ```
#[derive(Clone, Copy, PartialEq)]
pub struct UpdateActions {
    /// "Atualizar agora" e "Tentar de novo".
    pub download: Callback<()>,
    /// "Depois".
    pub postpone: Callback<()>,
    /// Rodar o instalador baixado (o app encerra).
    pub install: Callback<()>,
}

/// Põe no contexto o `Signal<AppUpdate>` e as [`UpdateActions`] a partir do
/// `Arc<dyn UpdateSource>` do contexto, e procura versão nova uma vez. Fica
/// acima do `Router`.
///
/// # Examples
///
/// ```
/// use daidalos_app::routes::library::UpdateHost;
/// use dioxus::prelude::*;
///
/// fn app() -> Element {
///     rsx! { UpdateHost { p { "rotas" } } }
/// }
/// # let _ = app;
/// ```
#[component]
pub fn UpdateHost(children: Element) -> Element {
    let source = use_context::<Arc<dyn UpdateSource>>();
    let state = use_context_provider(|| Signal::new(AppUpdate::default()));
    let driver = use_hook(|| UpdateDriver::new(source, state));
    let checker = driver.clone();
    use_hook(move || {
        spawn(async move { checker.check().await });
    });
    let actions = use_update_actions(driver);
    use_context_provider(move || actions);
    children
}

/// Os pedidos ligados ao `driver`: o `use_callback` os roda no escopo de quem
/// os criou, e é lá que a tarefa vive.
fn use_update_actions(driver: UpdateDriver) -> UpdateActions {
    let downloader = driver.clone();
    let download = use_callback(move |()| {
        let driver = downloader.clone();
        spawn(async move { driver.download().await });
    });
    let postponer = driver.clone();
    let postpone = use_callback(move |()| postponer.postpone());
    let install = use_callback(move |()| {
        let driver = driver.clone();
        spawn(async move { driver.install().await });
    });
    UpdateActions {
        download,
        postpone,
        install,
    }
}

/// Pede a instalação quando o instalador está baixado e `writing` (as
/// gravações a caminho) é zero. Quem chama é a rota da biblioteca: sair do
/// editor já gravou o pendente. Sem o [`UpdateHost`] acima, nada.
pub(super) fn use_install_when_ready(writing: Signal<u32>) {
    let state = try_use_context::<Signal<AppUpdate>>();
    let actions = try_use_context::<UpdateActions>();
    use_effect(move || {
        let (Some(state), Some(actions)) = (state, actions) else {
            return;
        };
        if matches!(*state.read(), AppUpdate::Downloaded(_)) && writing() == 0 {
            actions.install.call(());
        }
    });
}

/// Conta `write` em `writing` enquanto ele não termina.
pub(super) async fn tracked<T>(mut writing: Signal<u32>, write: impl Future<Output = T>) -> T {
    *writing.write() += 1;
    let outcome = write.await;
    *writing.write() -= 1;
    outcome
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::sync::{Arc, Mutex};
    use std::task::Poll;
    use std::time::Duration;

    use dioxus::core::{NoOpMutations, ScopeId};
    use tokio::sync::mpsc::UnboundedSender;
    use tokio::sync::oneshot;

    use super::*;
    use crate::routes::Route;
    use crate::routes::routed_test_app::RoutedApp;
    use crate::services::{
        DownloadChunk, ScriptedUpdateSource, UpdateFuture, UpdateSource, UpdateVersion,
    };
    use crate::state::AppUpdate;
    use crate::test_support::ScriptedLibraryRepository;

    async fn settle(dom: &mut VirtualDom) -> String {
        for _ in 0..6 {
            let _ = tokio::time::timeout(Duration::from_millis(20), dom.wait_for_work()).await;
            dom.render_immediate(&mut NoOpMutations);
        }
        dioxus_ssr::render(dom)
    }

    /// Anuncia a 0.2.0 e só entrega o instalador quando o teste manda.
    struct GatedUpdateSource(Mutex<Option<oneshot::Receiver<()>>>);

    impl UpdateSource for GatedUpdateSource {
        fn check(&self) -> UpdateFuture<'_, Option<UpdateVersion>> {
            Box::pin(async { Ok(Some(UpdateVersion::new("0.2.0"))) })
        }

        fn download(&self, _chunks: UnboundedSender<DownloadChunk>) -> UpdateFuture<'_, Vec<u8>> {
            let gate = self.0.lock().unwrap().take().expect("downloads once");
            Box::pin(async move {
                gate.await.expect("the test opens the gate");
                Ok(b"exe".to_vec())
            })
        }

        fn install(&self, _package: Vec<u8>) -> UpdateFuture<'_, ()> {
            Box::pin(async { Ok(()) })
        }
    }

    /// A tela que pede o download assim que há versão.
    #[component]
    fn AsksToDownload() -> Element {
        let state = use_context::<Signal<AppUpdate>>();
        let actions = use_context::<UpdateActions>();
        use_effect(move || {
            if matches!(*state.read(), AppUpdate::Available(_)) {
                actions.download.call(());
            }
        });
        rsx! { p { "pedindo" } }
    }

    #[component]
    fn Shown(visible: Signal<bool>) -> Element {
        let state = use_context::<Signal<AppUpdate>>();
        rsx! {
            p { "{state():?}" }
            if visible() {
                AsksToDownload {}
            }
        }
    }

    #[component]
    fn HostUnderTest(visible: Signal<bool>) -> Element {
        rsx! { UpdateHost { Shown { visible } } }
    }

    /// O `UpdateHost` montado sobre `source`, com a tela que pede o download
    /// presente enquanto `visible`.
    fn host(source: Arc<dyn UpdateSource>, asks: bool) -> (VirtualDom, Signal<bool>) {
        #[component]
        fn Root() -> Element {
            let visible = use_context::<Signal<bool>>();
            rsx! { HostUnderTest { visible } }
        }
        let mut dom = VirtualDom::new(Root);
        let visible = dom.in_scope(ScopeId::ROOT, || Signal::new(asks));
        dom.provide_root_context(visible);
        dom.provide_root_context(source);
        dom.rebuild_in_place();
        (dom, visible)
    }

    #[tokio::test]
    async fn opening_the_app_checks_once_and_keeps_the_version() {
        let source = Arc::new(ScriptedUpdateSource::default().announcing("0.2.0"));
        let (mut dom, _) = host(source.clone(), false);
        let html = settle(&mut dom).await;
        assert!(html.contains("Available"), "{html}");
        settle(&mut dom).await;
        assert_eq!(source.checked(), 1);
    }

    #[tokio::test]
    async fn the_download_goes_on_after_the_screen_that_asked_is_gone() {
        let (open, gate) = oneshot::channel();
        let source = Arc::new(GatedUpdateSource(Mutex::new(Some(gate))));
        let (mut dom, mut visible) = host(source, true);
        let html = settle(&mut dom).await;
        assert!(html.contains("Downloading"), "{html}");
        dom.in_runtime(|| visible.set(false));
        settle(&mut dom).await;
        open.send(()).expect("the download is still waiting");
        let html = settle(&mut dom).await;
        assert!(html.contains("Downloaded"), "{html}");
    }

    fn nothing(_: ()) {}

    /// Ações que só contam os pedidos de instalação em `installs`.
    fn counting_installs(installs: Rc<Cell<u32>>) -> UpdateActions {
        UpdateActions {
            download: Callback::new(nothing),
            postpone: Callback::new(nothing),
            install: Callback::new(move |()| installs.set(installs.get() + 1)),
        }
    }

    /// A biblioteca roteada com o instalador já baixado e as instalações
    /// contadas.
    fn library_with_a_download() -> (RoutedApp, Rc<Cell<u32>>) {
        let fake = Arc::new(ScriptedLibraryRepository::default());
        let app = RoutedApp::at(Route::Library {}, fake);
        let installs = Rc::new(Cell::new(0));
        let counted = installs.clone();
        let (state, actions) = app.dom.in_scope(ScopeId::ROOT, || {
            let state = Signal::new(AppUpdate::Downloaded(UpdateVersion::new("0.2.0")));
            (state, counting_installs(counted))
        });
        app.dom.provide_root_context(state);
        app.dom.provide_root_context(actions);
        (app, installs)
    }

    #[tokio::test]
    async fn a_finished_download_installs_once_the_library_is_on_screen() {
        let (mut app, installs) = library_with_a_download();
        app.mount();
        app.settle().await;
        app.settle().await;
        assert_eq!(installs.get(), 1);
    }

    #[component]
    fn Writing(writing: Signal<u32>) -> Element {
        use_install_when_ready(writing);
        rsx! {}
    }

    #[tokio::test]
    async fn a_pending_write_holds_the_installation() {
        #[component]
        fn Root() -> Element {
            let writing = use_context::<Signal<u32>>();
            rsx! { Writing { writing } }
        }
        let installs = Rc::new(Cell::new(0));
        let counted = installs.clone();
        let mut dom = VirtualDom::new(Root);
        let (state, mut writing, actions) = dom.in_scope(ScopeId::ROOT, || {
            let state = Signal::new(AppUpdate::Downloaded(UpdateVersion::new("0.2.0")));
            (state, Signal::new(1_u32), counting_installs(counted))
        });
        dom.provide_root_context(state);
        dom.provide_root_context(writing);
        dom.provide_root_context(actions);
        dom.rebuild_in_place();
        settle(&mut dom).await;
        assert_eq!(installs.get(), 0);
        dom.in_runtime(|| writing.set(0));
        settle(&mut dom).await;
        assert_eq!(installs.get(), 1);
    }

    #[tokio::test]
    async fn a_write_is_counted_only_while_it_runs() {
        let dom = VirtualDom::new(|| rsx! {});
        let writing = dom.in_scope(ScopeId::ROOT, || Signal::new(0_u32));
        let _runtime = dioxus::core::RuntimeGuard::new(dom.runtime());
        let (finish, finished) = oneshot::channel::<()>();
        let mut write = std::pin::pin!(tracked(writing, finished));
        std::future::poll_fn(|context| {
            assert!(write.as_mut().poll(context).is_pending());
            Poll::Ready(())
        })
        .await;
        assert_eq!(*writing.peek(), 1);
        finish.send(()).expect("the write is waiting");
        write.await.expect("the write ends");
        assert_eq!(*writing.peek(), 0);
    }
}
