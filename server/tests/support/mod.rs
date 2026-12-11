//! Fakes das portas públicas para os testes de integração (os de `src/test_support.rs`
//! são `#[cfg(test)]` e não chegam aqui), e o router com uma conta logada.

#![allow(
    dead_code,
    reason = "cada arquivo de server/tests/ é um binário e usa só parte do apoio"
)]

use std::error::Error;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, PoisonError};

use axum::Router;
use axum::body::Body;
use axum::extract::connect_info::MockConnectInfo;
use axum::http::{Method, Request, StatusCode};
use daidalos_api::auth::UserRole;
use daidalos_server::app::{AppPorts, AppState, build_router};
use daidalos_server::modules::users::{PgUserRepository, UsersService};
use daidalos_server::ports::Clock;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};
use tower::ServiceExt;

/// Erro de qualquer passo do apoio.
pub(crate) type SupportError = Box<dyn Error>;

const ACCOUNT: (&str, &str) = ("mestre", "labirinto");

/// Relógio parado numa hora fixa, que só anda com [`FakeClock::advance`].
pub(crate) struct FakeClock {
    now: Mutex<OffsetDateTime>,
}

impl FakeClock {
    pub(crate) fn new(at: OffsetDateTime) -> Self {
        Self {
            now: Mutex::new(at),
        }
    }

    pub(crate) fn advance(&self, by: Duration) {
        let mut now = self.now.lock().unwrap_or_else(PoisonError::into_inner);
        *now += by;
    }
}

impl Clock for FakeClock {
    fn now(&self) -> OffsetDateTime {
        *self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Status e corpo JSON (`Null` quando vazio) de uma resposta.
pub(crate) struct Reply {
    pub(crate) status: StatusCode,
    pub(crate) body: Value,
}

/// O router real e o token da conta logada nele.
pub(crate) struct SignedIn {
    pub(crate) router: Router,
    pub(crate) token: String,
}

/// Monta o [`SignedIn`] sobre o banco do `#[sqlx::test]`, com o relógio dado.
pub(crate) async fn signed_in(
    pool: &PgPool,
    clock: Arc<dyn Clock>,
) -> Result<SignedIn, SupportError> {
    let ports = AppPorts {
        clock,
        ..AppPorts::production()
    };
    create_account(pool, &ports, ACCOUNT).await?;
    let peer = SocketAddr::from(([10, 0, 0, 1], 40_000));
    let router = build_router(AppState::new(pool.clone(), ports)?).layer(MockConnectInfo(peer));
    let token = login(&router, ACCOUNT).await?;
    Ok(SignedIn { router, token })
}

async fn create_account(
    pool: &PgPool,
    ports: &AppPorts,
    (username, password): (&str, &str),
) -> Result<(), SupportError> {
    let users = UsersService::new(
        Arc::new(PgUserRepository::new(pool.clone())),
        Arc::clone(&ports.hasher),
        Arc::clone(&ports.ids),
    );
    users
        .create(username, password.into(), UserRole::User)
        .await?;
    Ok(())
}

async fn login(
    router: &Router,
    (username, password): (&str, &str),
) -> Result<String, SupportError> {
    let body = json!({"username": username, "password": password, "remember": true});
    let reply = send(
        router,
        json_request(Method::POST, "/auth/login", None, Some(&body))?,
    )
    .await?;
    let token = reply.body["token"]
        .as_str()
        .ok_or("login answered without a token")?;
    Ok(token.to_owned())
}

/// Requisição com `Authorization: Bearer` quando há token e corpo JSON quando há corpo.
pub(crate) fn json_request(
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Option<&Value>,
) -> Result<Request<Body>, SupportError> {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(token) = token {
        builder = builder.header("authorization", format!("Bearer {token}"));
    }
    let Some(body) = body else {
        return Ok(builder.body(Body::empty())?);
    };
    let builder = builder.header("content-type", "application/json");
    Ok(builder.body(Body::from(body.to_string()))?)
}

/// Manda a requisição pelo router (`oneshot`) e lê o corpo.
pub(crate) async fn send(router: &Router, request: Request<Body>) -> Result<Reply, SupportError> {
    let response = router.clone().oneshot(request).await?;
    let status = response.status();
    let bytes = response.into_body().collect().await?.to_bytes();
    let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    Ok(Reply { status, body })
}
