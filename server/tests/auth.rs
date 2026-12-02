//! `POST /auth/login`, `GET /me` e `POST /auth/logout` pelo `Router` real contra o
//! Postgres, com o relógio falso no `AppState` e as contas criadas pelo `UsersService`.

mod support;

use std::net::SocketAddr;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::connect_info::MockConnectInfo;
use axum::http::{HeaderMap, Method, Request, StatusCode};
use daidalos_api::auth::UserRole;
use daidalos_server::app::{AppPorts, AppState, build_router};
use daidalos_server::modules::users::{PgUserRepository, UsersService};
use daidalos_server::ports::Clock;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use support::FakeClock;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use tower::ServiceExt;

type TestResult = Result<(), Box<dyn std::error::Error>>;
type Outcome = Result<Reply, Box<dyn std::error::Error>>;

const START: OffsetDateTime = datetime!(2026-12-01 00:00 UTC);

struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    body: Value,
}

struct Harness {
    router: Router,
    clock: Arc<FakeClock>,
    pool: PgPool,
}

async fn create_accounts(pool: &PgPool, ports: &AppPorts) -> TestResult {
    let repository = Arc::new(PgUserRepository::new(pool.clone()));
    let users = UsersService::new(
        repository,
        Arc::clone(&ports.hasher),
        Arc::clone(&ports.ids),
    );
    users
        .create("mestre", "labirinto".into(), UserRole::Admin)
        .await?;
    users
        .create("icaro", "asas-de-cera".into(), UserRole::User)
        .await?;
    Ok(())
}

async fn harness(pool: PgPool) -> Result<Harness, Box<dyn std::error::Error>> {
    let clock = Arc::new(FakeClock::new(START));
    let shared_clock: Arc<dyn Clock> = clock.clone();
    let ports = AppPorts {
        clock: shared_clock,
        ..AppPorts::production()
    };
    create_accounts(&pool, &ports).await?;
    let peer = SocketAddr::from(([10, 0, 0, 1], 40_000));
    let router = build_router(AppState::new(pool.clone(), ports)?).layer(MockConnectInfo(peer));
    Ok(Harness {
        router,
        clock,
        pool,
    })
}

impl Harness {
    async fn send(&self, request: Request<Body>) -> Outcome {
        let response = self.router.clone().oneshot(request).await?;
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response.into_body().collect().await?.to_bytes();
        let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        Ok(Reply {
            status,
            headers,
            body,
        })
    }

    async fn login_raw(&self, body: &Value) -> Outcome {
        let request = Request::builder()
            .method(Method::POST)
            .uri("/auth/login")
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))?;
        self.send(request).await
    }

    async fn login(&self, username: &str, password: &str, remember: bool) -> Outcome {
        let body = json!({"username": username, "password": password, "remember": remember});
        self.login_raw(&body).await
    }

    async fn token_of(
        &self,
        username: &str,
        password: &str,
    ) -> Result<String, Box<dyn std::error::Error>> {
        let reply = self.login(username, password, true).await?;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
        Ok(reply.body["token"].as_str().unwrap_or_default().to_owned())
    }

    async fn with_token(&self, method: Method, uri: &str, token: Option<&str>) -> Outcome {
        let mut builder = Request::builder().method(method).uri(uri);
        if let Some(token) = token {
            builder = builder.header("authorization", format!("Bearer {token}"));
        }
        self.send(builder.body(Body::empty())?).await
    }

    async fn me(&self, token: Option<&str>) -> Outcome {
        self.with_token(Method::GET, "/me", token).await
    }

    async fn logout(&self, token: Option<&str>) -> Outcome {
        self.with_token(Method::POST, "/auth/logout", token).await
    }

    async fn stored_expiries(&self) -> Result<Vec<OffsetDateTime>, sqlx::Error> {
        sqlx::query_scalar("SELECT expires_at FROM sessions ORDER BY expires_at")
            .fetch_all(&self.pool)
            .await
    }
}

fn is_64_lower_hex(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

#[sqlx::test(migrations = "./migrations")]
async fn login_returns_a_64_hex_token_and_the_user(pool: PgPool) -> TestResult {
    let harness = harness(pool).await?;

    let reply = harness.login("mestre", "labirinto", true).await?;

    assert_eq!(reply.status, StatusCode::OK);
    let token = reply.body["token"].as_str().unwrap_or_default();
    assert!(is_64_lower_hex(token), "{token:?}");
    assert_eq!(reply.body["user"]["username"], "mestre");
    assert_eq!(reply.body["user"]["role"], "admin");
    let expiries = harness.stored_expiries().await?;
    assert_eq!(expiries, vec![START + Duration::days(30)]);
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn login_without_remember_lasts_12_hours(pool: PgPool) -> TestResult {
    let harness = harness(pool).await?;

    let reply = harness.login("mestre", "labirinto", false).await?;

    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(
        harness.stored_expiries().await?,
        vec![START + Duration::hours(12)]
    );
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn uppercase_username_logs_in_too(pool: PgPool) -> TestResult {
    let harness = harness(pool).await?;

    let reply = harness.login("MESTRE", "labirinto", true).await?;

    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.body["user"]["username"], "mestre");
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn wrong_password_and_unknown_user_get_the_same_401(pool: PgPool) -> TestResult {
    let harness = harness(pool).await?;

    let wrong_password = harness.login("mestre", "minotauro", true).await?;
    let unknown_user = harness.login("teseu", "labirinto", true).await?;

    assert_eq!(wrong_password.status, StatusCode::UNAUTHORIZED);
    assert_eq!(unknown_user.status, StatusCode::UNAUTHORIZED);
    assert_eq!(wrong_password.body, json!({"code": "INVALID_CREDENTIALS"}));
    assert_eq!(unknown_user.body, wrong_password.body);
    assert_eq!(
        harness.stored_expiries().await?,
        Vec::<OffsetDateTime>::new()
    );
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn unknown_field_is_400_invalid_body(pool: PgPool) -> TestResult {
    let harness = harness(pool).await?;
    let body =
        json!({"username": "mestre", "password": "labirinto", "remember": true, "admin": true});

    let reply = harness.login_raw(&body).await?;

    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(reply.body, json!({"code": "INVALID_BODY"}));
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn sixth_attempt_in_the_minute_is_429_without_any_time(pool: PgPool) -> TestResult {
    let harness = harness(pool).await?;
    for attempt in 1..=5 {
        let reply = harness.login("Mestre", "minotauro", true).await?;
        assert_eq!(reply.status, StatusCode::UNAUTHORIZED, "attempt {attempt}");
    }

    let reply = harness.login("mestre", "labirinto", true).await?;

    assert_eq!(reply.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(reply.body, json!({"code": "RATE_LIMITED"}));
    assert!(reply.headers.get("retry-after").is_none());
    assert!(
        !reply
            .body
            .to_string()
            .chars()
            .any(|char| char.is_ascii_digit())
    );
    harness.clock.advance(Duration::seconds(61));
    assert_eq!(
        harness.login("mestre", "labirinto", true).await?.status,
        StatusCode::OK
    );
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn me_without_header_is_401_unauthenticated(pool: PgPool) -> TestResult {
    let harness = harness(pool).await?;

    let reply = harness.me(None).await?;

    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    assert_eq!(reply.body, json!({"code": "UNAUTHENTICATED"}));
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn me_answers_only_the_owner_of_each_token(pool: PgPool) -> TestResult {
    let harness = harness(pool).await?;
    let mestre = harness.token_of("mestre", "labirinto").await?;
    let icaro = harness.token_of("icaro", "asas-de-cera").await?;

    let as_mestre = harness.me(Some(&mestre)).await?;
    let as_icaro = harness.me(Some(&icaro)).await?;

    assert_eq!(as_mestre.status, StatusCode::OK);
    assert_eq!(as_mestre.body["user"]["username"], "mestre");
    assert_eq!(as_icaro.status, StatusCode::OK);
    assert_eq!(as_icaro.body["user"]["username"], "icaro");
    assert_eq!(as_icaro.body["user"]["role"], "user");
    assert_ne!(as_icaro.body["user"]["id"], as_mestre.body["user"]["id"]);
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn unknown_or_malformed_token_is_401(pool: PgPool) -> TestResult {
    let harness = harness(pool).await?;
    harness.token_of("mestre", "labirinto").await?;

    let unknown = harness.me(Some(&"ab".repeat(32))).await?;
    let malformed = harness.me(Some("abc")).await?;

    assert_eq!(unknown.status, StatusCode::UNAUTHORIZED);
    assert_eq!(malformed.status, StatusCode::UNAUTHORIZED);
    assert_eq!(malformed.body, json!({"code": "UNAUTHENTICATED"}));
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn expired_session_is_401_and_its_row_is_gone(pool: PgPool) -> TestResult {
    let harness = harness(pool).await?;
    let token = harness.token_of("mestre", "labirinto").await?;

    harness.clock.advance(Duration::days(31));
    let reply = harness.me(Some(&token)).await?;

    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        harness.stored_expiries().await?,
        Vec::<OffsetDateTime>::new()
    );
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn me_after_half_the_term_extends_the_row(pool: PgPool) -> TestResult {
    let harness = harness(pool).await?;
    let token = harness.token_of("mestre", "labirinto").await?;

    harness.clock.advance(Duration::days(16));
    let reply = harness.me(Some(&token)).await?;

    assert_eq!(reply.status, StatusCode::OK);
    let renewed = START + Duration::days(16) + Duration::days(30);
    assert_eq!(harness.stored_expiries().await?, vec![renewed]);
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn logout_ends_only_that_session(pool: PgPool) -> TestResult {
    let harness = harness(pool).await?;
    let first = harness.token_of("mestre", "labirinto").await?;
    let second = harness.token_of("mestre", "labirinto").await?;

    let reply = harness.logout(Some(&first)).await?;

    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    assert_eq!(
        harness.me(Some(&first)).await?.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(harness.me(Some(&second)).await?.status, StatusCode::OK);
    assert_eq!(
        harness.logout(Some(&first)).await?.status,
        StatusCode::NO_CONTENT
    );
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn logout_without_header_or_with_garbage_is_204(pool: PgPool) -> TestResult {
    let harness = harness(pool).await?;
    let token = harness.token_of("mestre", "labirinto").await?;

    assert_eq!(harness.logout(None).await?.status, StatusCode::NO_CONTENT);
    assert_eq!(
        harness.logout(Some("lixo")).await?.status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(harness.me(Some(&token)).await?.status, StatusCode::OK);
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn health_stays_open_without_authentication(pool: PgPool) -> TestResult {
    let harness = harness(pool).await?;

    let reply = harness.with_token(Method::GET, "/health", None).await?;

    assert_eq!(reply.status, StatusCode::OK);
    Ok(())
}
