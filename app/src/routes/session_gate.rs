//! A guarda da sessão: as rotas sob ela só aparecem com sessão conferida. Sem
//! sessão, qualquer rota cai no login; enquanto o `GET /me` não responde, a
//! abertura. A rota do login leva à biblioteca assim que a sessão entra.

use std::sync::Arc;

use daidalos_api::auth::LoginRequest;
use dioxus::prelude::*;

use crate::routes::Route;
use crate::routes::boot::{BootPhase, BootScreen};
use crate::routes::login::LoginScreen;
use crate::services::{
    AuthApi, AuthFailure, CredentialStore, LibraryRepository, SessionToken, WallClock,
};
use crate::state::{LibraryDriver, LibraryView, SessionDriver, SessionPhase, SignedOutNotice};

/// As portas da sessão que a raiz de composição monta antes da janela, com o
/// token já lido do cofre: a primeira tela sai certa (abertura ou login).
#[derive(Clone)]
pub struct SessionPorts {
    /// A API do auth.
    pub api: Arc<dyn AuthApi>,
    /// O cofre do token.
    pub store: Arc<dyn CredentialStore>,
    /// O token guardado ao abrir o app.
    pub stored: Option<SessionToken>,
    /// Mapas, pastas, tags e lixeira no server.
    pub library: Arc<dyn LibraryRepository>,
    /// O "agora" e o fuso da data relativa.
    pub clock: Arc<dyn WallClock>,
}

/// Põe no contexto o `Signal<SessionPhase>` e o [`SessionDriver`] que a guarda,
/// o login e a barra de título leem; o `Signal<LibraryView>`, o
/// [`LibraryDriver`], o repositório e o relógio das telas da biblioteca e do
/// editor; e dispara a abertura uma vez.
pub fn use_session_root(ports: SessionPorts) {
    let SessionPorts {
        api,
        store,
        stored,
        library,
        clock,
    } = ports;
    let phase = use_context_provider(|| Signal::new(SessionPhase::at_launch(stored)));
    let driver = use_context_provider(|| SessionDriver::new(api, store, phase));
    provide_library(library, clock, driver.clone());
    use_hook(move || {
        // O driver não é `Send`: roda no executor do Dioxus, nunca no tokio.
        spawn(async move { driver.launch().await });
    });
}

fn provide_library(
    library: Arc<dyn LibraryRepository>,
    clock: Arc<dyn WallClock>,
    session: SessionDriver,
) {
    let view = use_context_provider(|| Signal::new(LibraryView::default()));
    let repository = Arc::clone(&library);
    use_context_provider(move || LibraryDriver::new(repository, session, view));
    use_context_provider(move || library);
    use_context_provider(move || clock);
}

/// O layout das rotas que pedem sessão. `Checking` → "Abrindo sua sessão";
/// `Reconnecting` → "Sem conexão" com o "Tentar agora"; `SignedOut` → troca
/// a rota pelo login sem pintar nada; `SignedIn` → a rota pedida.
///
/// # Examples
///
/// ```
/// use daidalos_app::routes::{Route, SessionGate};
/// use dioxus::prelude::*;
///
/// // A guarda é o layout da biblioteca e do editor; ela lê a sessão do contexto.
/// fn app() -> Element {
///     rsx! { Router::<Route> {} }
/// }
/// # let _: fn() -> Element = SessionGate;
/// ```
#[component]
pub fn SessionGate() -> Element {
    let phase = use_context::<Signal<SessionPhase>>();
    let driver = use_context::<SessionDriver>();
    use_effect(move || {
        if matches!(*phase.read(), SessionPhase::SignedOut { .. }) {
            navigator().replace(Route::Login {});
        }
    });
    match *phase.read() {
        SessionPhase::Checking => rsx! {
            BootScreen { phase: BootPhase::Checking, on_retry: |()| {} }
        },
        SessionPhase::Reconnecting { .. } => rsx! {
            BootScreen { phase: BootPhase::Offline, on_retry: move |()| driver.retry_now() }
        },
        SessionPhase::SignedOut { .. } => rsx! {},
        SessionPhase::SignedIn { .. } => rsx! { Outlet::<Route> {} },
    }
}

/// O aviso que o login mostra: só fora de uma sessão, o motivo da saída.
fn notice_of(phase: &SessionPhase) -> Option<SignedOutNotice> {
    match phase {
        SessionPhase::SignedOut { notice } => *notice,
        _ => None,
    }
}

/// A rota do login: liga o formulário ao [`SessionDriver::sign_in`]. Enquanto
/// o pedido corre, `busy`; a falha volta para a tela depois. Com a sessão
/// aberta, troca a rota pela biblioteca.
///
/// # Examples
///
/// ```
/// use daidalos_app::routes::{LoginRoute, Route};
/// use dioxus::prelude::*;
///
/// // `Route::Login` mostra este componente; ele lê a sessão do contexto.
/// assert_eq!(Route::Login {}.to_string(), "/login");
/// # let _: fn() -> Element = LoginRoute;
/// ```
#[component]
pub fn LoginRoute() -> Element {
    let phase = use_context::<Signal<SessionPhase>>();
    let driver = use_context::<SessionDriver>();
    let mut busy = use_signal(|| false);
    let mut failure = use_signal(|| None::<AuthFailure>);
    use_effect(move || {
        if matches!(*phase.read(), SessionPhase::SignedIn { .. }) {
            navigator().replace(Route::Library {});
        }
    });
    rsx! {
        LoginScreen {
            notice: notice_of(&phase.read()),
            failure: failure(),
            busy: busy(),
            on_submit: move |request: LoginRequest| {
                let driver = driver.clone();
                busy.set(true);
                spawn(async move {
                    let outcome = driver.sign_in(&request).await;
                    // A falha só depois do `busy`: o formulário limpa a senha
                    // quando (falha, busy) chega a (credenciais erradas, false).
                    failure.set(outcome.err());
                    busy.set(false);
                });
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routes::routed_test_app::{RoutedApp, signed_in_as};
    use crate::test_support::ScriptedLibraryRepository;

    /// O app em `path`; a biblioteca do fake não tem resposta (lê como falha).
    fn app_at(path: Route, start: SessionPhase) -> RoutedApp {
        RoutedApp::at(path, start, Arc::new(ScriptedLibraryRepository::default()))
    }

    fn render_at_launch(start: SessionPhase) -> String {
        app_at(Route::Library {}, start).mount()
    }

    #[test]
    fn checking_shows_the_opening_and_never_the_library() {
        let html = render_at_launch(SessionPhase::Checking);
        assert!(html.contains(">Abrindo sua sessão</h1>"), "{html}");
        assert!(!html.contains("library-frame"), "{html}");
    }

    #[test]
    fn reconnecting_shows_offline_and_never_the_library() {
        let html = render_at_launch(SessionPhase::Reconnecting { attempt: 3 });
        assert!(html.contains(">Sem conexão com o servidor</h1>"), "{html}");
        assert!(html.contains(">Tentar agora</button>"), "{html}");
        assert!(!html.contains("library-frame"), "{html}");
    }

    #[test]
    fn signed_out_paints_nothing_of_the_library() {
        let html = render_at_launch(SessionPhase::SignedOut { notice: None });
        assert!(!html.contains("library-frame"), "{html}");
    }

    #[test]
    fn signed_in_shows_the_library_with_the_account() {
        let html = render_at_launch(signed_in_as("mestre"));
        assert!(html.contains("class=\"library-frame\""), "{html}");
        assert!(
            html.contains("<span class=\"title-bar__user\">mestre</span>"),
            "{html}"
        );
    }

    #[tokio::test]
    async fn signed_out_lands_on_the_login_with_the_ended_session_notice() {
        let notice = Some(SignedOutNotice::SessionEnded);
        let mut app = app_at(Route::Library {}, SessionPhase::SignedOut { notice });
        app.mount();
        let html = app.settle().await;
        assert!(html.contains("id=\"login-username\""), "{html}");
        assert!(html.contains("Sua sessão terminou."), "{html}");
        assert_eq!(app.route(), "/login");
    }

    #[tokio::test]
    async fn signing_in_on_the_login_opens_the_library() {
        let signed_out = SessionPhase::SignedOut { notice: None };
        let mut app = app_at(Route::Login {}, signed_out);
        app.mount();
        app.settle().await;
        let mut phase = app.phase;
        app.dom.in_runtime(|| phase.set(signed_in_as("mestre")));
        let html = app.settle().await;
        assert_eq!(app.route(), "/");
        assert!(html.contains("class=\"library-frame\""), "{html}");
        assert!(!html.contains("id=\"login-username\""), "{html}");
    }

    #[tokio::test]
    async fn signing_out_in_the_library_goes_back_to_the_login() {
        let mut app = app_at(Route::Library {}, signed_in_as("mestre"));
        app.mount();
        app.settle().await;
        let mut phase = app.phase;
        app.dom
            .in_runtime(|| phase.set(SessionPhase::SignedOut { notice: None }));
        let html = app.settle().await;
        assert!(html.contains("id=\"login-username\""), "{html}");
        assert!(!html.contains("library-frame"), "{html}");
    }

    #[tokio::test]
    async fn the_login_with_an_open_session_goes_to_the_library() {
        let mut app = app_at(Route::Login {}, signed_in_as("mestre"));
        app.mount();
        let html = app.settle().await;
        assert_eq!(app.route(), "/");
        assert!(html.contains("class=\"library-frame\""), "{html}");
    }

    #[test]
    fn the_login_notice_only_exists_outside_a_session() {
        let ended = Some(SignedOutNotice::SessionEnded);
        assert_eq!(notice_of(&SessionPhase::SignedOut { notice: ended }), ended);
        assert_eq!(notice_of(&SessionPhase::Checking), None);
        assert_eq!(notice_of(&signed_in_as("mestre")), None);
    }
}
