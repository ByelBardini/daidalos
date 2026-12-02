//! A guarda da sessão: as rotas sob ela só aparecem com sessão conferida. Sem
//! sessão, qualquer rota cai no login; enquanto o `GET /me` não responde, a
//! abertura. A rota do login leva ao editor assim que a sessão entra.

use std::sync::Arc;

use daidalos_api::auth::LoginRequest;
use dioxus::prelude::*;

use crate::routes::Route;
use crate::routes::boot::{BootPhase, BootScreen};
use crate::routes::login::LoginScreen;
use crate::services::{AuthApi, AuthFailure, CredentialStore, SessionToken};
use crate::state::{SessionDriver, SessionPhase, SignedOutNotice};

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
}

/// Põe no contexto o `Signal<SessionPhase>` e o [`SessionDriver`] que a guarda,
/// o login e a barra de título leem, e dispara a abertura uma vez.
pub fn use_session_root(ports: SessionPorts) {
    let SessionPorts { api, store, stored } = ports;
    let phase = use_context_provider(|| Signal::new(SessionPhase::at_launch(stored)));
    let driver = use_context_provider(|| SessionDriver::new(api, store, phase));
    use_hook(move || {
        // O driver não é `Send`: roda no executor do Dioxus, nunca no tokio.
        spawn(async move { driver.launch().await });
    });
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
/// // A guarda é o layout de `Route::Editor`; ela lê a sessão do contexto.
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
/// aberta, troca a rota pelo editor.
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
            navigator().replace(Route::Editor {});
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
    use std::rc::Rc;
    use std::time::Duration;

    use daidalos_api::auth::{SessionUser, UserRole};
    use dioxus::core::{NoOpMutations, ScopeId};
    use dioxus::history::{History, MemoryHistory};

    use super::*;
    use crate::i18n::Translator;
    use crate::test_support::{InMemoryCredentialStore, ScriptedAuthApi};

    fn app_router() -> Element {
        rsx! { Router::<Route> {} }
    }

    /// O app roteado com a fase fixa no contexto; o `Signal` volta para o teste
    /// mudar a fase de fora.
    fn routed_dom(start: SessionPhase) -> (VirtualDom, Signal<SessionPhase>) {
        routed_dom_at(Route::Editor {}, start)
    }

    fn routed_dom_at(path: Route, start: SessionPhase) -> (VirtualDom, Signal<SessionPhase>) {
        let mut dom = VirtualDom::new(app_router);
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        let history: Rc<dyn History> = Rc::new(MemoryHistory::with_initial_path(path));
        dom.provide_root_context(history);
        let phase = dom.in_scope(ScopeId::ROOT, || Signal::new(start));
        let api = Arc::new(ScriptedAuthApi::default());
        let store = Arc::new(InMemoryCredentialStore::default());
        dom.provide_root_context(phase);
        dom.provide_root_context(SessionDriver::new(api, store, phase));
        dom.rebuild_in_place();
        (dom, phase)
    }

    /// Roda os efeitos (a troca de rota) até a árvore parar de mudar.
    async fn settle(dom: &mut VirtualDom) {
        for _ in 0..4 {
            let _ = tokio::time::timeout(Duration::from_millis(20), dom.wait_for_work()).await;
            dom.render_immediate(&mut NoOpMutations);
        }
    }

    fn signed_in_as(username: &str) -> SessionPhase {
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

    fn render_at_launch(start: SessionPhase) -> String {
        dioxus_ssr::render(&routed_dom(start).0)
    }

    #[test]
    fn checking_shows_the_opening_and_never_the_editor() {
        let html = render_at_launch(SessionPhase::Checking);
        assert!(html.contains(">Abrindo sua sessão</h1>"), "{html}");
        assert!(!html.contains("editor-frame"), "{html}");
    }

    #[test]
    fn reconnecting_shows_offline_and_never_the_editor() {
        let html = render_at_launch(SessionPhase::Reconnecting { attempt: 3 });
        assert!(html.contains(">Sem conexão com o servidor</h1>"), "{html}");
        assert!(html.contains(">Tentar agora</button>"), "{html}");
        assert!(!html.contains("editor-frame"), "{html}");
    }

    #[test]
    fn signed_out_paints_nothing_of_the_editor() {
        let html = render_at_launch(SessionPhase::SignedOut { notice: None });
        assert!(!html.contains("editor-frame"), "{html}");
    }

    #[test]
    fn signed_in_shows_the_editor_with_the_account() {
        let html = render_at_launch(signed_in_as("mestre"));
        assert!(html.contains("class=\"editor-frame\""), "{html}");
        assert!(
            html.contains("<span class=\"title-bar__user\">mestre</span>"),
            "{html}"
        );
        assert!(
            html.contains("aria-label=\"Sair da conta mestre\""),
            "{html}"
        );
    }

    #[tokio::test]
    async fn signed_out_lands_on_the_login_with_the_ended_session_notice() {
        let notice = Some(SignedOutNotice::SessionEnded);
        let (mut dom, _phase) = routed_dom(SessionPhase::SignedOut { notice });
        settle(&mut dom).await;
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("id=\"login-username\""), "{html}");
        assert!(html.contains("Sua sessão terminou."), "{html}");
        assert!(!html.contains("editor-frame"), "{html}");
    }

    #[tokio::test]
    async fn signing_in_on_the_login_opens_the_editor() {
        let signed_out = SessionPhase::SignedOut { notice: None };
        let (mut dom, mut phase) = routed_dom_at(Route::Login {}, signed_out);
        settle(&mut dom).await;
        dom.in_runtime(|| phase.set(signed_in_as("mestre")));
        settle(&mut dom).await;
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("class=\"editor-frame\""), "{html}");
        assert!(!html.contains("id=\"login-username\""), "{html}");
    }

    #[tokio::test]
    async fn signing_out_in_the_editor_goes_back_to_the_login() {
        let (mut dom, mut phase) = routed_dom(signed_in_as("mestre"));
        settle(&mut dom).await;
        dom.in_runtime(|| phase.set(SessionPhase::SignedOut { notice: None }));
        settle(&mut dom).await;
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("id=\"login-username\""), "{html}");
        assert!(!html.contains("editor-frame"), "{html}");
    }

    #[tokio::test]
    async fn the_login_with_an_open_session_goes_to_the_editor() {
        let (mut dom, _phase) = routed_dom_at(Route::Login {}, signed_in_as("mestre"));
        settle(&mut dom).await;
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("class=\"editor-frame\""), "{html}");
    }

    #[test]
    fn the_login_notice_only_exists_outside_a_session() {
        let ended = Some(SignedOutNotice::SessionEnded);
        assert_eq!(notice_of(&SessionPhase::SignedOut { notice: ended }), ended);
        assert_eq!(notice_of(&SessionPhase::Checking), None);
        assert_eq!(notice_of(&signed_in_as("mestre")), None);
    }
}
