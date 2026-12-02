//! Fronteira do banco para as sessões: a trait e a implementação em `sqlx`.

use std::future::Future;
use std::pin::Pin;

use sqlx::{FromRow, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use super::domain::{Session, SessionTerm};
use crate::modules::users::{User, UserRepositoryError, UserRow};
use crate::ports::TokenDigest;

const SELECT_BY_DIGEST: &str = "SELECT s.id AS session_id, s.expires_at, s.persistent, \
     u.id, u.username, u.password_hash, u.role \
     FROM sessions s JOIN users u ON u.id = s.user_id WHERE s.token_hash = $1";

/// Futuro de uma operação do repositório; em caixa para a trait servir como `dyn`.
pub type SessionRepositoryFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, SessionRepositoryError>> + Send + 'a>>;

/// Onde as sessões moram; o token só aparece pelo digest (SHA-256).
///
/// # Examples
///
/// ```no_run
/// use std::sync::Arc;
/// use daidalos_server::modules::sessions::{PgSessionRepository, SessionRepository};
/// use daidalos_server::ports::TokenDigest;
///
/// # async fn lookup(pool: sqlx::PgPool) -> Result<(), daidalos_server::modules::sessions::SessionRepositoryError> {
/// let sessions: Arc<dyn SessionRepository> = Arc::new(PgSessionRepository::new(pool));
/// let found = sessions.find_by_digest(&TokenDigest([7; 32])).await?;
/// assert!(found.is_none());
/// # Ok(())
/// # }
/// ```
pub trait SessionRepository: Send + Sync {
    /// Grava a sessão nova com o digest do token dela.
    ///
    /// # Errors
    ///
    /// [`SessionRepositoryError::Database`] quando o banco recusa (digest repetido, usuário inexistente).
    fn insert<'a>(
        &'a self,
        session: &'a Session,
        digest: &'a TokenDigest,
    ) -> SessionRepositoryFuture<'a, ()>;

    /// A sessão desse digest com o dono dela, numa consulta só.
    ///
    /// # Errors
    ///
    /// [`SessionRepositoryError::CorruptUser`] quando a conta do dono está fora da regra.
    fn find_by_digest<'a>(
        &'a self,
        digest: &'a TokenDigest,
    ) -> SessionRepositoryFuture<'a, Option<(Session, User)>>;

    /// Move o vencimento da sessão (a renovação deslizante).
    ///
    /// # Errors
    ///
    /// [`SessionRepositoryError::Database`] quando o banco falha.
    fn extend(&self, id: Uuid, expires_at: OffsetDateTime) -> SessionRepositoryFuture<'_, ()>;

    /// Apaga a sessão desse digest (o logout); `true` quando havia uma.
    ///
    /// # Errors
    ///
    /// [`SessionRepositoryError::Database`] quando o banco falha.
    fn delete_by_digest<'a>(&'a self, digest: &'a TokenDigest)
    -> SessionRepositoryFuture<'a, bool>;

    /// Apaga a sessão pelo id (a vencida, quando alguém a usa).
    ///
    /// # Errors
    ///
    /// [`SessionRepositoryError::Database`] quando o banco falha.
    fn delete(&self, id: Uuid) -> SessionRepositoryFuture<'_, ()>;
}

/// Falha do repositório de sessões.
///
/// # Examples
///
/// ```
/// use daidalos_server::modules::sessions::SessionRepositoryError;
/// use daidalos_server::modules::users::UserRepositoryError;
///
/// let error = SessionRepositoryError::CorruptUser(UserRepositoryError::CorruptRow {
///     id: uuid::Uuid::nil(),
///     reason: "role must be admin or user, got \"owner\"".into(),
/// });
/// assert!(error.to_string().starts_with("the session owner row is corrupt"));
/// ```
#[derive(Debug, thiserror::Error)]
pub enum SessionRepositoryError {
    /// A conta dona da sessão não vira [`User`].
    #[error("the session owner row is corrupt: {0}")]
    CorruptUser(#[source] UserRepositoryError),
    /// O banco falhou.
    #[error("the sessions query failed: {0}")]
    Database(#[source] sqlx::Error),
}

/// [`SessionRepository`] sobre o Postgres.
///
/// # Examples
///
/// ```no_run
/// # fn build(pool: sqlx::PgPool) {
/// let sessions = daidalos_server::modules::sessions::PgSessionRepository::new(pool);
/// # }
/// ```
#[derive(Debug, Clone)]
pub struct PgSessionRepository {
    pool: PgPool,
}

impl PgSessionRepository {
    /// O repositório sobre o pool do server.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn insert_row(
        &self,
        session: &Session,
        digest: &TokenDigest,
    ) -> Result<(), SessionRepositoryError> {
        sqlx::query(
            "INSERT INTO sessions (id, user_id, token_hash, expires_at, persistent) \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(session.id)
        .bind(session.user_id)
        .bind(digest.0.as_slice())
        .bind(session.expires_at)
        .bind(session.term.is_persistent())
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(SessionRepositoryError::Database)
    }

    async fn select_by_digest(
        &self,
        digest: &TokenDigest,
    ) -> Result<Option<(Session, User)>, SessionRepositoryError> {
        let row: Option<SessionUserRow> = sqlx::query_as(SELECT_BY_DIGEST)
            .bind(digest.0.as_slice())
            .fetch_optional(&self.pool)
            .await
            .map_err(SessionRepositoryError::Database)?;
        row.map(SessionUserRow::into_session_and_user).transpose()
    }

    async fn update_expiry(
        &self,
        id: Uuid,
        expires_at: OffsetDateTime,
    ) -> Result<(), SessionRepositoryError> {
        sqlx::query("UPDATE sessions SET expires_at = $2 WHERE id = $1")
            .bind(id)
            .bind(expires_at)
            .execute(&self.pool)
            .await
            .map(|_| ())
            .map_err(SessionRepositoryError::Database)
    }

    async fn delete_row_by_digest(
        &self,
        digest: &TokenDigest,
    ) -> Result<bool, SessionRepositoryError> {
        sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
            .bind(digest.0.as_slice())
            .execute(&self.pool)
            .await
            .map(|done| done.rows_affected() > 0)
            .map_err(SessionRepositoryError::Database)
    }

    async fn delete_row(&self, id: Uuid) -> Result<(), SessionRepositoryError> {
        sqlx::query("DELETE FROM sessions WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map(|_| ())
            .map_err(SessionRepositoryError::Database)
    }
}

impl SessionRepository for PgSessionRepository {
    fn insert<'a>(
        &'a self,
        session: &'a Session,
        digest: &'a TokenDigest,
    ) -> SessionRepositoryFuture<'a, ()> {
        Box::pin(self.insert_row(session, digest))
    }

    fn find_by_digest<'a>(
        &'a self,
        digest: &'a TokenDigest,
    ) -> SessionRepositoryFuture<'a, Option<(Session, User)>> {
        Box::pin(self.select_by_digest(digest))
    }

    fn extend(&self, id: Uuid, expires_at: OffsetDateTime) -> SessionRepositoryFuture<'_, ()> {
        Box::pin(self.update_expiry(id, expires_at))
    }

    fn delete_by_digest<'a>(
        &'a self,
        digest: &'a TokenDigest,
    ) -> SessionRepositoryFuture<'a, bool> {
        Box::pin(self.delete_row_by_digest(digest))
    }

    fn delete(&self, id: Uuid) -> SessionRepositoryFuture<'_, ()> {
        Box::pin(self.delete_row(id))
    }
}

#[derive(FromRow)]
struct SessionUserRow {
    session_id: Uuid,
    expires_at: OffsetDateTime,
    persistent: bool,
    #[sqlx(flatten)]
    user: UserRow,
}

impl SessionUserRow {
    fn into_session_and_user(self) -> Result<(Session, User), SessionRepositoryError> {
        let user = User::try_from(self.user).map_err(SessionRepositoryError::CorruptUser)?;
        let session = Session {
            id: self.session_id,
            user_id: user.id,
            expires_at: self.expires_at,
            term: SessionTerm::from_remember(self.persistent),
        };
        Ok((session, user))
    }
}
