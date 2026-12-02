//! A conversa do app com o auth do server: `POST /auth/login`, `GET /me` e
//! `POST /auth/logout`, com o token em `Authorization: Bearer`.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use daidalos_api::auth::{LoginRequest, LoginResponse, MeResponse, SessionUser};
use reqwest::{Client, RequestBuilder, Response, StatusCode};

use super::ServerUrl;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

/// Token da sessão do app; o `Debug` nunca mostra o valor.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::SessionToken;
///
/// let token = SessionToken::new("abc123");
/// assert_eq!(token.as_str(), "abc123");
/// assert_eq!(format!("{token:?}"), "SessionToken(***)");
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct SessionToken(String);

impl SessionToken {
    /// Embrulha o token devolvido pelo login ou lido do cofre.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::SessionToken;
    ///
    /// assert_eq!(SessionToken::new(String::from("t")).as_str(), "t");
    /// ```
    #[must_use]
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// O texto do token, para o cabeçalho e o cofre.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::SessionToken;
    ///
    /// assert_eq!(SessionToken::new("t").as_str(), "t");
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SessionToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SessionToken(***)")
    }
}

/// Por que uma chamada do auth não deu certo, do jeito que a tela precisa saber.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AuthFailure {
    /// O login recusou usuário e senha (401 do `POST /auth/login`).
    #[error("username or password refused by the server")]
    InvalidCredentials,
    /// O token não vale mais (401 do `GET /me` ou do logout).
    #[error("session token refused by the server")]
    Unauthenticated,
    /// Tentativas demais (429).
    #[error("too many attempts, server answered 429")]
    RateLimited,
    /// O server não respondeu: conexão recusada, DNS ou tempo esgotado.
    #[error("server unreachable")]
    Offline,
    /// Qualquer outra resposta ou corpo fora do contrato.
    #[error("unexpected answer from the server")]
    Unexpected,
}

/// Futuro devolvido pelo [`AuthApi`]: `Send` e em caixa, para caber em `Arc<dyn AuthApi>`.
pub type AuthFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, AuthFailure>> + Send + 'a>>;

/// As três chamadas do auth; o fake é o `ScriptedAuthApi` dos testes.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
/// use daidalos_app::services::{AuthApi, HttpAuthApi, ServerUrl};
///
/// let url = ServerUrl::parse("http://127.0.0.1:8790").unwrap();
/// let api: Arc<dyn AuthApi> = Arc::new(HttpAuthApi::new(url).unwrap());
/// # drop(api);
/// ```
pub trait AuthApi: Send + Sync {
    /// Entra com usuário e senha.
    fn login<'a>(&'a self, request: &'a LoginRequest) -> AuthFuture<'a, LoginResponse>;
    /// Confere o token e devolve o dono da sessão.
    fn me<'a>(&'a self, token: &'a SessionToken) -> AuthFuture<'a, SessionUser>;
    /// Encerra a sessão no server.
    fn logout<'a>(&'a self, token: &'a SessionToken) -> AuthFuture<'a, ()>;
}

/// O cliente HTTP não subiu (TLS ou configuração).
#[derive(Debug, thiserror::Error)]
#[error("http client must build with rustls and a {timeout_secs} s timeout: {source}")]
pub struct HttpClientBuildError {
    timeout_secs: u64,
    source: reqwest::Error,
}

/// [`AuthApi`] por HTTP (`reqwest`), com tempo de 10 s por requisição.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{HttpAuthApi, ServerUrl};
///
/// let url = ServerUrl::parse("http://127.0.0.1:8790").unwrap();
/// assert!(HttpAuthApi::new(url).is_ok());
/// ```
#[derive(Debug, Clone)]
pub struct HttpAuthApi {
    client: Client,
    server: ServerUrl,
}

impl HttpAuthApi {
    /// Monta o cliente para o server do endereço dado.
    ///
    /// # Errors
    ///
    /// [`HttpClientBuildError`] quando o `reqwest` não consegue montar o cliente.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::{HttpAuthApi, ServerUrl};
    ///
    /// let api = HttpAuthApi::new(ServerUrl::from_build().unwrap());
    /// assert!(api.is_ok());
    /// ```
    pub fn new(server: ServerUrl) -> Result<Self, HttpClientBuildError> {
        let client = Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .build()
            .map_err(|source| HttpClientBuildError {
                timeout_secs: REQUEST_TIMEOUT.as_secs(),
                source,
            })?;
        Ok(Self { client, server })
    }

    async fn send(
        &self,
        request: RequestBuilder,
        on_unauthorized: AuthFailure,
    ) -> Result<Response, AuthFailure> {
        let response = request
            .send()
            .await
            .map_err(|error| transport_failure(&error))?;
        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }
        tracing::debug!(%status, url = %response.url(), "auth request refused");
        Err(status_failure(status, on_unauthorized))
    }

    fn authorized_get(&self, path: &str, token: &SessionToken) -> RequestBuilder {
        self.client
            .get(self.server.endpoint(path))
            .bearer_auth(token.as_str())
    }

    fn authorized_post(&self, path: &str, token: &SessionToken) -> RequestBuilder {
        self.client
            .post(self.server.endpoint(path))
            .bearer_auth(token.as_str())
    }
}

impl AuthApi for HttpAuthApi {
    fn login<'a>(&'a self, request: &'a LoginRequest) -> AuthFuture<'a, LoginResponse> {
        Box::pin(async move {
            let builder = self
                .client
                .post(self.server.endpoint("/auth/login"))
                .json(request);
            let response = self.send(builder, AuthFailure::InvalidCredentials).await?;
            response
                .json::<LoginResponse>()
                .await
                .map_err(|error| body_failure(&error))
        })
    }

    fn me<'a>(&'a self, token: &'a SessionToken) -> AuthFuture<'a, SessionUser> {
        Box::pin(async move {
            let builder = self.authorized_get("/me", token);
            let response = self.send(builder, AuthFailure::Unauthenticated).await?;
            let body = response.json::<MeResponse>().await;
            body.map(|me| me.user).map_err(|error| body_failure(&error))
        })
    }

    fn logout<'a>(&'a self, token: &'a SessionToken) -> AuthFuture<'a, ()> {
        Box::pin(async move {
            let builder = self.authorized_post("/auth/logout", token);
            self.send(builder, AuthFailure::Unauthenticated).await?;
            Ok(())
        })
    }
}

fn transport_failure(error: &reqwest::Error) -> AuthFailure {
    if error.is_connect() || error.is_timeout() {
        log_unreachable(error);
        return AuthFailure::Offline;
    }
    unexpected("auth request failed before an answer", error)
}

fn body_failure(error: &reqwest::Error) -> AuthFailure {
    if error.is_timeout() {
        return AuthFailure::Offline;
    }
    unexpected("auth answer outside the contract", error)
}

fn status_failure(status: StatusCode, on_unauthorized: AuthFailure) -> AuthFailure {
    match status {
        StatusCode::UNAUTHORIZED => on_unauthorized,
        StatusCode::TOO_MANY_REQUESTS => AuthFailure::RateLimited,
        _ => unexpected("auth answered an unexpected status", &status),
    }
}

// Cada macro do `tracing` expande em vários ramos; uma macro por função mantém quem
// chama abaixo do limite de complexidade cognitiva no Clippy do workspace.
fn log_unreachable(error: &reqwest::Error) {
    tracing::debug!(%error, "auth server unreachable");
}

fn unexpected(context: &'static str, detail: &dyn fmt::Display) -> AuthFailure {
    tracing::warn!(%detail, context, "auth call failed");
    AuthFailure::Unexpected
}

#[cfg(test)]
mod tests {
    use daidalos_api::auth::UserRole;

    use super::*;
    use crate::test_support::{CannedHttpServer, closed_server_url};

    const LOGIN_BODY: &str =
        r#"{"token":"tok123","user":{"id":"u1","username":"mestre","role":"admin"}}"#;
    const ME_BODY: &str = r#"{"user":{"id":"u1","username":"mestre","role":"admin"}}"#;

    fn api_for(server: &CannedHttpServer) -> HttpAuthApi {
        HttpAuthApi::new(server.url()).unwrap()
    }

    fn mestre_login() -> LoginRequest {
        LoginRequest::new("mestre", "segredo-forte", true).unwrap()
    }

    #[tokio::test]
    async fn login_ok_returns_response_and_posts_json() {
        let server = CannedHttpServer::answering("200 OK", LOGIN_BODY).await;
        let response = api_for(&server).login(&mestre_login()).await.unwrap();
        assert_eq!(response.token, "tok123");
        assert_eq!(response.user.role, UserRole::Admin);
        let request = server.received_request().await;
        assert!(request.starts_with("POST /auth/login "), "{request}");
        assert!(request.contains(r#""remember":true"#), "{request}");
    }

    #[tokio::test]
    async fn login_unauthorized_is_invalid_credentials() {
        let server = CannedHttpServer::answering("401 Unauthorized", "{}").await;
        let failure = api_for(&server).login(&mestre_login()).await.unwrap_err();
        assert_eq!(failure, AuthFailure::InvalidCredentials);
    }

    #[tokio::test]
    async fn login_too_many_requests_is_rate_limited() {
        let server = CannedHttpServer::answering("429 Too Many Requests", "{}").await;
        let failure = api_for(&server).login(&mestre_login()).await.unwrap_err();
        assert_eq!(failure, AuthFailure::RateLimited);
    }

    #[tokio::test]
    async fn me_sends_bearer_and_returns_user() {
        let server = CannedHttpServer::answering("200 OK", ME_BODY).await;
        let token = SessionToken::new("tok123");
        let user = api_for(&server).me(&token).await.unwrap();
        assert_eq!(user.username, "mestre");
        let request = server.received_request().await.to_ascii_lowercase();
        assert!(request.starts_with("get /me "), "{request}");
        assert!(
            request.contains("authorization: bearer tok123\r\n"),
            "{request}"
        );
    }

    #[tokio::test]
    async fn me_unauthorized_is_unauthenticated() {
        let server = CannedHttpServer::answering("401 Unauthorized", "{}").await;
        let failure = api_for(&server)
            .me(&SessionToken::new("t"))
            .await
            .unwrap_err();
        assert_eq!(failure, AuthFailure::Unauthenticated);
    }

    #[tokio::test]
    async fn me_server_error_is_unexpected() {
        let server = CannedHttpServer::answering("500 Internal Server Error", "{}").await;
        let failure = api_for(&server)
            .me(&SessionToken::new("t"))
            .await
            .unwrap_err();
        assert_eq!(failure, AuthFailure::Unexpected);
    }

    #[tokio::test]
    async fn me_body_outside_contract_is_unexpected() {
        let server = CannedHttpServer::answering("200 OK", r#"{"nope":1}"#).await;
        let failure = api_for(&server)
            .me(&SessionToken::new("t"))
            .await
            .unwrap_err();
        assert_eq!(failure, AuthFailure::Unexpected);
    }

    #[tokio::test]
    async fn logout_posts_with_bearer() {
        let server = CannedHttpServer::answering("204 No Content", "").await;
        api_for(&server)
            .logout(&SessionToken::new("tok123"))
            .await
            .unwrap();
        let request = server.received_request().await.to_ascii_lowercase();
        assert!(request.starts_with("post /auth/logout "), "{request}");
        assert!(
            request.contains("authorization: bearer tok123\r\n"),
            "{request}"
        );
    }

    #[tokio::test]
    async fn closed_port_is_offline() {
        let api = HttpAuthApi::new(closed_server_url()).unwrap();
        let failure = api.me(&SessionToken::new("t")).await.unwrap_err();
        assert_eq!(failure, AuthFailure::Offline);
    }

    #[test]
    fn token_debug_hides_value() {
        let shown = format!("{:?}", SessionToken::new("tok123"));
        assert_eq!(shown, "SessionToken(***)");
    }
}
