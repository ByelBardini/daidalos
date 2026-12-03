//! Executa a máquina da sessão contra o `AuthApi` e o `CredentialStore` e
//! publica cada fase no `Signal<SessionPhase>` que a interface lê.

use std::sync::Arc;

use daidalos_api::auth::LoginRequest;
use dioxus::prelude::{ReadableExt, Signal, WritableExt};
use tokio::sync::Notify;

use super::session::{SessionEffect, SessionPhase, retry_delay};
use crate::services::{AuthApi, AuthFailure, CredentialStore, SessionToken};

/// Dono das transições da sessão: chama o server, aplica os efeitos no cofre
/// e escreve a fase no `Signal`. Clonar divide o mesmo estado (o "Tentar
/// agora" chama [`SessionDriver::retry_now`] num clone enquanto a abertura espera).
///
/// # Examples
///
/// ```no_run
/// use std::sync::Arc;
/// use daidalos_app::services::{HttpAuthApi, KeyringCredentialStore, ServerUrl};
/// use daidalos_app::state::{SessionDriver, SessionPhase};
/// use dioxus::prelude::Signal;
///
/// let api = Arc::new(HttpAuthApi::new(ServerUrl::from_build()?)?);
/// let store = Arc::new(KeyringCredentialStore::open()?);
/// let driver = SessionDriver::new(api, store, Signal::new(SessionPhase::Checking));
/// # drop(driver);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone)]
pub struct SessionDriver {
    api: Arc<dyn AuthApi>,
    store: Arc<dyn CredentialStore>,
    phase: Signal<SessionPhase>,
    retry: Arc<Notify>,
}

impl SessionDriver {
    /// Liga o driver às portas e ao `Signal` da fase.
    ///
    /// # Examples
    ///
    /// Ver [`SessionDriver`].
    #[must_use]
    pub fn new(
        api: Arc<dyn AuthApi>,
        store: Arc<dyn CredentialStore>,
        phase: Signal<SessionPhase>,
    ) -> Self {
        Self {
            api,
            store,
            phase,
            retry: Arc::new(Notify::new()),
        }
    }

    /// A abertura: lê o cofre e, com token, confere no server até ter resposta,
    /// esperando 1, 2, 4, 8, 10, 10… s entre as tentativas sem resposta.
    pub async fn launch(&self) {
        let stored = self.load_stored_token();
        let mut phase = SessionPhase::at_launch(stored.clone());
        self.show(phase.clone());
        let Some(token) = stored else { return };
        loop {
            let result = self.api.me(&token).await;
            let (next, effects) = phase.on_me_result(token.clone(), result);
            self.apply(next.clone(), effects);
            let SessionPhase::Reconnecting { attempt } = next else {
                return;
            };
            self.wait_before_retry(attempt).await;
            phase = next;
        }
    }

    /// "Tentar agora": encerra a espera em curso da abertura.
    pub fn retry_now(&self) {
        self.retry.notify_waiters();
    }

    /// Entra com o formulário; a falha volta para a tela e a fase não muda.
    ///
    /// # Errors
    ///
    /// O [`AuthFailure`] do `POST /auth/login`.
    pub async fn sign_in(&self, request: &LoginRequest) -> Result<(), AuthFailure> {
        let response = self.api.login(request).await?;
        let (phase, effects) = SessionPhase::on_signed_in(response, request.remember());
        self.apply(phase, effects);
        Ok(())
    }

    /// Sair: avisa o server e vai ao login mesmo sem resposta dele.
    pub async fn sign_out(&self) {
        if let Some(token) = self.current_token()
            && let Err(failure) = self.api.logout(&token).await
        {
            tracing::warn!(%failure, "logout not confirmed by the server, signing out locally");
        }
        let (phase, effects) = SessionPhase::on_signed_out();
        self.apply(phase, effects);
    }

    /// O server recusou o token numa rota da biblioteca ou do editor (401):
    /// apaga o cofre e vai ao login com "Sua sessão terminou".
    pub fn expire(&self) {
        let (phase, effects) = SessionPhase::on_unauthorized();
        self.apply(phase, effects);
    }

    /// O token da sessão aberta; fora dela, nenhum.
    pub(crate) fn current_token(&self) -> Option<SessionToken> {
        match &*self.phase.peek() {
            SessionPhase::SignedIn { token, .. } => Some(token.clone()),
            _ => None,
        }
    }

    async fn wait_before_retry(&self, attempt: u32) {
        let delay = retry_delay(attempt);
        // Timeout esgotado ou "Tentar agora": os dois levam à próxima conferência.
        let _ = tokio::time::timeout(delay, self.retry.notified()).await;
    }

    fn load_stored_token(&self) -> Option<SessionToken> {
        self.store.load().unwrap_or_else(|error| {
            tracing::warn!(%error, "stored session unreadable, opening the login");
            None
        })
    }

    fn apply(&self, phase: SessionPhase, effects: Vec<SessionEffect>) {
        for effect in effects {
            self.apply_effect(&effect);
        }
        self.show(phase);
    }

    fn apply_effect(&self, effect: &SessionEffect) {
        let outcome = match effect {
            SessionEffect::StoreToken(token) => self.store.save(token),
            SessionEffect::ClearStoredToken => self.store.clear(),
        };
        if let Err(error) = outcome {
            tracing::warn!(%error, "vault refused the session change, keeping it in memory only");
        }
    }

    fn show(&self, phase: SessionPhase) {
        let mut signal = self.phase;
        signal.set(phase);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use daidalos_api::auth::{LoginResponse, SessionUser, UserRole};
    use dioxus::core::{RuntimeGuard, ScopeId, VNode, VirtualDom};
    use dioxus::prelude::Element;
    use tokio::time::Instant;

    use super::*;
    use crate::state::SignedOutNotice;
    use crate::test_support::{AuthCall, InMemoryCredentialStore, ScriptedAuthApi};

    struct DriverFixture {
        driver: SessionDriver,
        api: Arc<ScriptedAuthApi>,
        store: Arc<InMemoryCredentialStore>,
        phase: Signal<SessionPhase>,
        _runtime: RuntimeGuard,
        _dom: VirtualDom,
    }

    fn empty_app() -> Element {
        VNode::empty()
    }

    impl DriverFixture {
        fn new(api: ScriptedAuthApi, store: InMemoryCredentialStore) -> Self {
            // O `Signal` só nasce e só é escrito dentro de um runtime do Dioxus.
            let dom = VirtualDom::new(empty_app);
            let runtime = RuntimeGuard::new(dom.runtime());
            let phase = dom.in_scope(ScopeId::ROOT, || Signal::new(SessionPhase::Checking));
            let (api, store) = (Arc::new(api), Arc::new(store));
            let driver = SessionDriver::new(api.clone(), store.clone(), phase);
            Self {
                driver,
                api,
                store,
                phase,
                _runtime: runtime,
                _dom: dom,
            }
        }

        fn phase(&self) -> SessionPhase {
            self.phase.peek().clone()
        }

        fn stored(&self) -> Option<SessionToken> {
            self.store.load().unwrap()
        }
    }

    fn master() -> SessionUser {
        SessionUser {
            id: String::from("1"),
            username: String::from("mestre"),
            role: UserRole::Admin,
        }
    }

    fn token() -> SessionToken {
        SessionToken::new("guardado")
    }

    fn store_with_token() -> InMemoryCredentialStore {
        let store = InMemoryCredentialStore::default();
        store.save(&token()).unwrap();
        store
    }

    fn signed_in(token: SessionToken, remember: bool) -> SessionPhase {
        SessionPhase::SignedIn {
            user: master(),
            token,
            remember,
        }
    }

    fn login_ok() -> LoginResponse {
        LoginResponse {
            token: String::from("novo"),
            user: master(),
        }
    }

    fn request(remember: bool) -> LoginRequest {
        LoginRequest::new("mestre", "senha-boa", remember).unwrap()
    }

    #[tokio::test(start_paused = true)]
    async fn launch_without_token_shows_login_without_calling_api() {
        let fixture = DriverFixture::new(
            ScriptedAuthApi::default(),
            InMemoryCredentialStore::default(),
        );
        fixture.driver.launch().await;
        assert_eq!(fixture.phase(), SessionPhase::SignedOut { notice: None });
        assert_eq!(fixture.api.calls(), Vec::new());
    }

    #[tokio::test(start_paused = true)]
    async fn launch_retries_after_one_then_two_seconds_until_signed_in() {
        let api = ScriptedAuthApi::default()
            .with_me(Err(AuthFailure::Offline))
            .with_me(Err(AuthFailure::Offline))
            .with_me(Ok(master()));
        let fixture = DriverFixture::new(api, store_with_token());
        let started = Instant::now();
        fixture.driver.launch().await;
        assert_eq!(started.elapsed(), Duration::from_secs(3));
        assert_eq!(fixture.phase(), signed_in(token(), true));
        assert_eq!(fixture.api.calls().len(), 3);
        assert_eq!(fixture.stored(), Some(token()));
    }

    #[tokio::test(start_paused = true)]
    async fn launch_shows_reconnecting_while_waiting() {
        let api = ScriptedAuthApi::default()
            .with_me(Err(AuthFailure::Offline))
            .with_me(Err(AuthFailure::Unauthenticated));
        let fixture = DriverFixture::new(api, store_with_token());
        let launch = fixture.driver.launch();
        let peek = async {
            tokio::time::sleep(Duration::from_millis(500)).await;
            fixture.phase()
        };
        let ((), waiting) = tokio::join!(launch, peek);
        assert_eq!(waiting, SessionPhase::Reconnecting { attempt: 1 });
    }

    #[tokio::test(start_paused = true)]
    async fn retry_now_cuts_the_wait_short() {
        let api = ScriptedAuthApi::default()
            .with_me(Err(AuthFailure::Offline))
            .with_me(Ok(master()));
        let fixture = DriverFixture::new(api, store_with_token());
        let started = Instant::now();
        let press = async {
            tokio::time::sleep(Duration::from_millis(100)).await;
            fixture.driver.retry_now();
        };
        tokio::join!(fixture.driver.launch(), press);
        assert_eq!(started.elapsed(), Duration::from_millis(100));
        assert_eq!(fixture.phase(), signed_in(token(), true));
    }

    #[tokio::test(start_paused = true)]
    async fn launch_unauthenticated_clears_vault_and_warns() {
        let api = ScriptedAuthApi::default().with_me(Err(AuthFailure::Unauthenticated));
        let fixture = DriverFixture::new(api, store_with_token());
        fixture.driver.launch().await;
        let notice = Some(SignedOutNotice::SessionEnded);
        assert_eq!(fixture.phase(), SessionPhase::SignedOut { notice });
        assert_eq!(fixture.stored(), None);
    }

    #[tokio::test(start_paused = true)]
    async fn sign_in_with_remember_keeps_token_in_vault() {
        let api = ScriptedAuthApi::default().with_login(Ok(login_ok()));
        let fixture = DriverFixture::new(api, InMemoryCredentialStore::default());
        fixture.driver.sign_in(&request(true)).await.unwrap();
        let fresh = SessionToken::new("novo");
        assert_eq!(fixture.stored(), Some(fresh.clone()));
        assert_eq!(fixture.phase(), signed_in(fresh, true));
    }

    #[tokio::test(start_paused = true)]
    async fn sign_in_without_remember_leaves_vault_empty() {
        let api = ScriptedAuthApi::default().with_login(Ok(login_ok()));
        let fixture = DriverFixture::new(api, InMemoryCredentialStore::default());
        fixture.driver.sign_in(&request(false)).await.unwrap();
        assert_eq!(fixture.stored(), None);
        assert_eq!(fixture.phase(), signed_in(SessionToken::new("novo"), false));
    }

    #[tokio::test(start_paused = true)]
    async fn sign_in_refused_returns_failure_and_keeps_phase() {
        let api = ScriptedAuthApi::default().with_login(Err(AuthFailure::InvalidCredentials));
        let fixture = DriverFixture::new(api, InMemoryCredentialStore::default());
        let answer = fixture.driver.sign_in(&request(true)).await;
        assert_eq!(answer, Err(AuthFailure::InvalidCredentials));
        assert_eq!(fixture.phase(), SessionPhase::Checking);
    }

    #[tokio::test(start_paused = true)]
    async fn sign_in_with_failing_vault_still_signs_in() {
        let api = ScriptedAuthApi::default().with_login(Ok(login_ok()));
        let fixture = DriverFixture::new(api, InMemoryCredentialStore::failing());
        fixture.driver.sign_in(&request(true)).await.unwrap();
        let fresh = SessionToken::new("novo");
        assert_eq!(fixture.phase(), signed_in(fresh, true));
    }

    #[tokio::test(start_paused = true)]
    async fn sign_out_offline_still_clears_vault_and_signs_out() {
        let api = ScriptedAuthApi::default()
            .with_login(Ok(login_ok()))
            .with_logout(Err(AuthFailure::Offline));
        let fixture = DriverFixture::new(api, InMemoryCredentialStore::default());
        fixture.driver.sign_in(&request(true)).await.unwrap();
        fixture.driver.sign_out().await;
        assert_eq!(fixture.phase(), SessionPhase::SignedOut { notice: None });
        assert_eq!(fixture.stored(), None);
        let logout = AuthCall::Logout(SessionToken::new("novo"));
        assert_eq!(fixture.api.calls().last(), Some(&logout));
    }

    #[tokio::test(start_paused = true)]
    async fn expire_clears_vault_and_ends_the_session() {
        let api = ScriptedAuthApi::default().with_login(Ok(login_ok()));
        let fixture = DriverFixture::new(api, InMemoryCredentialStore::default());
        fixture.driver.sign_in(&request(true)).await.unwrap();
        fixture.driver.expire();
        let notice = Some(SignedOutNotice::SessionEnded);
        assert_eq!(fixture.phase(), SessionPhase::SignedOut { notice });
        assert_eq!(fixture.stored(), None);
        assert_eq!(fixture.driver.current_token(), None);
    }
}
