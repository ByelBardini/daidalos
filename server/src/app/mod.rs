//! Monta o `Router` da API: o estado compartilhado, os módulos e o log de cada requisição.

use std::sync::Arc;
use std::time::Instant;

use axum::Router;
use axum::extract::Request;
use axum::middleware::{self, Next};
use axum::response::Response;
use sqlx::PgPool;

use crate::auth::LoginRateLimiter;
use crate::config::InitialAdmin;
use crate::infrastructure::{
    Argon2PasswordHasher, RandomSessionTokens, SystemClock, UuidV7Generator,
};
use crate::modules;
use crate::modules::folders::{FoldersService, PgFolderRepository};
use crate::modules::maps::{MapsService, PgMapRepository};
use crate::modules::sessions::{PgSessionRepository, SessionsPorts, SessionsService};
use crate::modules::tags::{PgTagRepository, TagsService};
use crate::modules::trash::{PgTrashRepository, TrashService};
use crate::modules::users::{InitialAdminOutcome, PgUserRepository, UsersError, UsersService};
use crate::ports::{Clock, IdGenerator, PasswordHashError, PasswordHasher, SessionTokens};

/// As portas que não são banco, escolhidas por quem monta o [`AppState`].
#[derive(Clone)]
pub struct AppPorts {
    /// O "agora" das sessões e do limite de tentativas.
    pub clock: Arc<dyn Clock>,
    /// Hash e conferência de senha.
    pub hasher: Arc<dyn PasswordHasher>,
    /// Sorteio e digest do token de sessão.
    pub tokens: Arc<dyn SessionTokens>,
    /// Ids novos.
    pub ids: Arc<dyn IdGenerator>,
}

impl AppPorts {
    /// Os adaptadores reais: relógio do sistema, argon2, `OsRng` + SHA-256 e UUID v7.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_server::app::AppPorts;
    ///
    /// assert!(AppPorts::production().clock.now().year() >= 2026);
    /// ```
    #[must_use]
    pub fn production() -> Self {
        Self {
            clock: Arc::new(SystemClock),
            hasher: Arc::new(Argon2PasswordHasher),
            tokens: Arc::new(RandomSessionTokens),
            ids: Arc::new(UuidV7Generator),
        }
    }
}

/// O que todo handler recebe por `State`.
///
/// # Examples
///
/// ```no_run
/// # async fn boot(pool: sqlx::PgPool) -> Result<(), daidalos_server::ports::PasswordHashError> {
/// use daidalos_server::app::{AppPorts, AppState, build_router};
///
/// let router = build_router(AppState::new(pool, AppPorts::production())?);
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct AppState {
    /// Pool do Postgres aberto no boot.
    pub pool: PgPool,
    /// Login, logout e a sessão de cada token (o extrator `AuthUser` usa).
    pub sessions: Arc<SessionsService>,
    /// Tentativas de login do último minuto.
    pub login_limiter: Arc<LoginRateLimiter>,
    /// As pastas da biblioteca de cada dono.
    pub folders: Arc<FoldersService>,
    /// Os mapas da biblioteca de cada dono.
    pub maps: Arc<MapsService>,
    /// As tags da biblioteca de cada dono e as tags de cada mapa.
    pub tags: Arc<TagsService>,
    /// A lixeira de cada dono: listar, restaurar, apagar de vez e esvaziar.
    pub trash: Arc<TrashService>,
}

impl AppState {
    /// O estado sobre o pool e as portas dadas, com os repositórios do Postgres
    /// e o hash falso do login gerado agora.
    ///
    /// # Errors
    ///
    /// [`PasswordHashError::Hashing`] quando o hash falso não pôde ser gerado.
    pub fn new(pool: PgPool, ports: AppPorts) -> Result<Self, PasswordHashError> {
        let library = LibraryServices::new(&pool, &ports);
        let sessions = SessionsService::with_fresh_decoy(SessionsPorts {
            sessions: Arc::new(PgSessionRepository::new(pool.clone())),
            users: Arc::new(PgUserRepository::new(pool.clone())),
            hasher: ports.hasher,
            tokens: ports.tokens,
            ids: ports.ids,
            clock: ports.clock,
        })?;
        Ok(Self {
            pool,
            sessions: Arc::new(sessions),
            login_limiter: Arc::new(LoginRateLimiter::default()),
            folders: library.folders,
            maps: library.maps,
            tags: library.tags,
            trash: library.trash,
        })
    }
}

struct LibraryServices {
    folders: Arc<FoldersService>,
    maps: Arc<MapsService>,
    tags: Arc<TagsService>,
    trash: Arc<TrashService>,
}

impl LibraryServices {
    fn new(pool: &PgPool, ports: &AppPorts) -> Self {
        let maps = Arc::new(MapsService::new(
            Arc::new(PgMapRepository::new(pool.clone())),
            Arc::clone(&ports.ids),
            Arc::clone(&ports.clock),
        ));
        let tags = TagsService::new(
            Arc::new(PgTagRepository::new(pool.clone())),
            Arc::clone(&maps),
            Arc::clone(&ports.ids),
            Arc::clone(&ports.clock),
        );
        Self {
            folders: Arc::new(folders_service(pool, ports)),
            maps,
            tags: Arc::new(tags),
            trash: Arc::new(TrashService::new(Arc::new(PgTrashRepository::new(
                pool.clone(),
            )))),
        }
    }
}

fn folders_service(pool: &PgPool, ports: &AppPorts) -> FoldersService {
    FoldersService::new(
        Arc::new(PgFolderRepository::new(pool.clone())),
        Arc::clone(&ports.ids),
        Arc::clone(&ports.clock),
    )
}

/// Cria no boot a conta admin do `.env` se ninguém tem esse nome; se já existe, não mexe.
///
/// # Errors
///
/// [`UsersError`] com o nome ou a senha fora da regra (só quando a conta ainda
/// não existe), falha do hash ou do banco.
///
/// # Examples
///
/// ```no_run
/// # async fn boot(pool: sqlx::PgPool, admin: daidalos_server::config::InitialAdmin)
/// # -> Result<(), daidalos_server::modules::users::UsersError> {
/// use daidalos_server::app::{AppPorts, seed_initial_admin};
///
/// let outcome = seed_initial_admin(&pool, &AppPorts::production(), &admin).await?;
/// assert!(!outcome.username().as_str().is_empty());
/// # Ok(())
/// # }
/// ```
pub async fn seed_initial_admin(
    pool: &PgPool,
    ports: &AppPorts,
    admin: &InitialAdmin,
) -> Result<InitialAdminOutcome, UsersError> {
    let users = UsersService::new(
        Arc::new(PgUserRepository::new(pool.clone())),
        Arc::clone(&ports.hasher),
        Arc::clone(&ports.ids),
    );
    users
        .ensure_admin(admin.username(), admin.password().to_owned())
        .await
}

/// O `Router` completo: um `router()` por módulo de `crate::modules`, com o log por requisição.
/// Servir com `into_make_service_with_connect_info::<SocketAddr>()`: o login lê o IP do
/// `ConnectInfo` para o limite de tentativas.
///
/// # Examples
///
/// ```no_run
/// # async fn serve(pool: sqlx::PgPool) -> Result<(), Box<dyn std::error::Error>> {
/// use std::net::SocketAddr;
/// use daidalos_server::app::{AppPorts, AppState, build_router};
///
/// let listener = tokio::net::TcpListener::bind("127.0.0.1:8790").await?;
/// let router = build_router(AppState::new(pool, AppPorts::production())?);
/// axum::serve(listener, router.into_make_service_with_connect_info::<SocketAddr>()).await?;
/// # Ok(())
/// # }
/// ```
pub fn build_router(state: AppState) -> Router {
    Router::new()
        .merge(modules::health::router())
        .merge(modules::sessions::router())
        .merge(modules::folders::router())
        .merge(modules::maps::router())
        .merge(modules::tags::router())
        .merge(modules::trash::router())
        .layer(middleware::from_fn(log_request))
        .with_state(state)
}

async fn log_request(request: Request, next: Next) -> Response {
    let method = request.method().clone();
    let path = request.uri().path().to_owned();
    let started = Instant::now();
    let response = next.run(request).await;
    tracing::info!(
        %method,
        %path,
        status = response.status().as_u16(),
        latency = ?started.elapsed(),
        "request"
    );
    response
}
