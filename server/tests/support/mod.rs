//! Fakes das portas públicas para os testes de integração (os de `src/test_support.rs`
//! são `#[cfg(test)]` e não chegam aqui), e o router com dois donos logados para
//! as rotas da biblioteca.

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

const OWNER_A: (&str, &str) = ("mestre", "labirinto");
const OWNER_B: (&str, &str) = ("icaro", "asas-de-cera");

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

/// O router real com o relógio dado e dois donos logados: A (`mestre`) e B (`icaro`).
pub(crate) struct TwoOwners {
    pub(crate) router: Router,
    pub(crate) token_a: String,
    pub(crate) token_b: String,
}

/// Monta o [`TwoOwners`] sobre o banco do `#[sqlx::test]`.
pub(crate) async fn two_owners(
    pool: &PgPool,
    clock: Arc<dyn Clock>,
) -> Result<TwoOwners, SupportError> {
    let ports = AppPorts {
        clock,
        ..AppPorts::production()
    };
    create_account(pool, &ports, OWNER_A).await?;
    create_account(pool, &ports, OWNER_B).await?;
    let peer = SocketAddr::from(([10, 0, 0, 1], 40_000));
    let router = build_router(AppState::new(pool.clone(), ports)?).layer(MockConnectInfo(peer));
    let token_a = login(&router, OWNER_A).await?;
    let token_b = login(&router, OWNER_B).await?;
    Ok(TwoOwners {
        router,
        token_a,
        token_b,
    })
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

/// `POST /folders` como o dono do token; devolve o id da pasta criada.
pub(crate) async fn create_folder(
    router: &Router,
    token: &str,
    name: &str,
    parent: Option<&str>,
) -> Result<String, SupportError> {
    let body = json!({"name": name, "parent_id": parent});
    let request = json_request(Method::POST, "/folders", Some(token), Some(&body))?;
    let reply = send(router, request).await?;
    if reply.status != StatusCode::CREATED {
        return Err(format!(
            "create folder must answer 201, got {} {}",
            reply.status, reply.body
        )
        .into());
    }
    let id = reply.body["id"]
        .as_str()
        .ok_or("created folder without an id")?;
    Ok(id.to_owned())
}

/// `POST /maps` como o dono do token; devolve o id do mapa criado.
pub(crate) async fn create_map(
    router: &Router,
    token: &str,
    name: &str,
    folder: Option<&str>,
) -> Result<String, SupportError> {
    let body = json!({"name": name, "folder_id": folder});
    let request = json_request(Method::POST, "/maps", Some(token), Some(&body))?;
    let reply = send(router, request).await?;
    if reply.status != StatusCode::CREATED {
        return Err(format!(
            "create map must answer 201, got {} {}",
            reply.status, reply.body
        )
        .into());
    }
    let id = reply.body["id"]
        .as_str()
        .ok_or("created map without an id")?;
    Ok(id.to_owned())
}

/// `POST /tags` como o dono do token; devolve o id da tag criada.
pub(crate) async fn create_tag(
    router: &Router,
    token: &str,
    name: &str,
) -> Result<String, SupportError> {
    let body = json!({"name": name});
    let request = json_request(Method::POST, "/tags", Some(token), Some(&body))?;
    let reply = send(router, request).await?;
    if reply.status != StatusCode::CREATED {
        return Err(format!(
            "create tag must answer 201, got {} {}",
            reply.status, reply.body
        )
        .into());
    }
    let id = reply.body["id"]
        .as_str()
        .ok_or("created tag without an id")?;
    Ok(id.to_owned())
}
