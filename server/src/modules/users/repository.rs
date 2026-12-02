//! Fronteira do banco para as contas: a trait e a implementação em `sqlx`.

use std::future::Future;
use std::pin::Pin;

use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use super::domain::{User, Username, parse_role, role_label};
use crate::ports::PasswordHash;

const USERNAME_UNIQUE_INDEX: &str = "users_username_lower_key";

/// Futuro de uma operação do repositório; em caixa para a trait servir como `dyn`.
pub type UserRepositoryFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, UserRepositoryError>> + Send + 'a>>;

/// Onde as contas moram.
///
/// # Examples
///
/// ```no_run
/// use std::sync::Arc;
/// use daidalos_server::modules::users::{PgUserRepository, UserRepository};
///
/// # async fn lookup(pool: sqlx::PgPool) -> Result<(), daidalos_server::modules::users::UserRepositoryError> {
/// let users: Arc<dyn UserRepository> = Arc::new(PgUserRepository::new(pool));
/// let found = users.find_by_username("MESTRE").await?;
/// assert!(found.is_some_and(|user| user.username.as_str() == "mestre"));
/// # Ok(())
/// # }
/// ```
pub trait UserRepository: Send + Sync {
    /// Grava a conta nova.
    ///
    /// # Errors
    ///
    /// [`UserRepositoryError::UsernameTaken`] quando o nome já existe em qualquer caixa.
    fn insert<'a>(&'a self, user: &'a User) -> UserRepositoryFuture<'a, ()>;

    /// A conta com esse nome, sem diferença de maiúscula.
    ///
    /// # Errors
    ///
    /// [`UserRepositoryError::Database`] quando o banco falha.
    fn find_by_username<'a>(&'a self, username: &'a str) -> UserRepositoryFuture<'a, Option<User>>;
}

/// Falha do repositório de contas.
///
/// # Examples
///
/// ```
/// use daidalos_server::modules::users::UserRepositoryError;
///
/// let error = UserRepositoryError::UsernameTaken { username: "mestre".into() };
/// assert_eq!(error.to_string(), "username \"mestre\" is already taken (in any letter case)");
/// ```
#[derive(Debug, thiserror::Error)]
pub enum UserRepositoryError {
    /// O índice `users_username_lower_key` recusou o nome.
    #[error("username {username:?} is already taken (in any letter case)")]
    UsernameTaken {
        /// O nome recusado.
        username: String,
    },
    /// Uma linha do banco não vira conta (papel ou nome fora da regra).
    #[error("user row {id} is corrupt: {reason}")]
    CorruptRow {
        /// Id da linha.
        id: Uuid,
        /// O que está fora da regra.
        reason: String,
    },
    /// O banco falhou.
    #[error("the users query failed: {0}")]
    Database(#[source] sqlx::Error),
}

/// [`UserRepository`] sobre o Postgres.
///
/// # Examples
///
/// ```no_run
/// # fn build(pool: sqlx::PgPool) {
/// let users = daidalos_server::modules::users::PgUserRepository::new(pool);
/// # }
/// ```
#[derive(Debug, Clone)]
pub struct PgUserRepository {
    pool: PgPool,
}

impl PgUserRepository {
    /// O repositório sobre o pool do server.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn insert_row(&self, user: &User) -> Result<(), UserRepositoryError> {
        sqlx::query("INSERT INTO users (id, username, password_hash, role) VALUES ($1, $2, $3, $4)")
            .bind(user.id)
            .bind(user.username.as_str())
            .bind(user.password_hash.as_str())
            .bind(role_label(user.role))
            .execute(&self.pool)
            .await
            .map(|_| ())
            .map_err(|error| insert_error(error, &user.username))
    }

    async fn select_by_username(
        &self,
        username: &str,
    ) -> Result<Option<User>, UserRepositoryError> {
        let row: Option<UserRow> = sqlx::query_as(
            "SELECT id, username, password_hash, role FROM users WHERE lower(username) = lower($1)",
        )
        .bind(username)
        .fetch_optional(&self.pool)
        .await
        .map_err(UserRepositoryError::Database)?;
        row.map(User::try_from).transpose()
    }
}

impl UserRepository for PgUserRepository {
    fn insert<'a>(&'a self, user: &'a User) -> UserRepositoryFuture<'a, ()> {
        Box::pin(self.insert_row(user))
    }

    fn find_by_username<'a>(&'a self, username: &'a str) -> UserRepositoryFuture<'a, Option<User>> {
        Box::pin(self.select_by_username(username))
    }
}

fn insert_error(error: sqlx::Error, username: &Username) -> UserRepositoryError {
    let violated = error
        .as_database_error()
        .and_then(sqlx::error::DatabaseError::constraint);
    if violated == Some(USERNAME_UNIQUE_INDEX) {
        return UserRepositoryError::UsernameTaken {
            username: username.as_str().to_owned(),
        };
    }
    UserRepositoryError::Database(error)
}

/// A linha de `users`; o repositório de sessões a reaproveita no `JOIN`.
#[derive(FromRow)]
pub(crate) struct UserRow {
    id: Uuid,
    username: String,
    password_hash: String,
    role: String,
}

impl TryFrom<UserRow> for User {
    type Error = UserRepositoryError;

    fn try_from(row: UserRow) -> Result<Self, Self::Error> {
        let corrupt = |reason: String| UserRepositoryError::CorruptRow { id: row.id, reason };
        let username = Username::try_from(row.username.as_str())
            .map_err(|error| corrupt(error.to_string()))?;
        let role = parse_role(&row.role)
            .ok_or_else(|| corrupt(format!("role must be admin or user, got {:?}", row.role)))?;
        Ok(Self {
            id: row.id,
            username,
            password_hash: PasswordHash::new(row.password_hash),
            role,
        })
    }
}
