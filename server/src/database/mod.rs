//! Pool de conexões do Postgres e as migrações de `server/migrations/`.

use std::time::Duration;

use sqlx::PgPool;
use sqlx::migrate::{MigrateError, Migrator};

use crate::config::DatabaseUrl;

/// As migrações embutidas no binário, aplicadas no boot (uma instância só na VPS).
static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// Abre o pool do Postgres na URL da configuração.
///
/// # Errors
///
/// [`DatabaseError::Connect`] citando a URL (sem a senha) quando o banco não responde.
///
/// # Examples
///
/// ```no_run
/// use daidalos_server::config::DatabaseUrl;
/// use daidalos_server::database::{connect, migrate};
///
/// # async fn boot() -> Result<(), Box<dyn std::error::Error>> {
/// let url = DatabaseUrl::try_from("postgres://daidalos:daidalos@localhost:5432/daidalos".to_owned())?;
/// let pool = connect(&url).await?;
/// migrate(&pool).await?;
/// # Ok(())
/// # }
/// ```
pub async fn connect(url: &DatabaseUrl) -> Result<PgPool, DatabaseError> {
    PgPool::connect(url.as_str())
        .await
        .map_err(|source| DatabaseError::Connect {
            url: url.redacted(),
            source,
        })
}

/// Aplica as migrações pendentes de `server/migrations/`.
///
/// # Errors
///
/// [`DatabaseError::Migrate`] com a migração que falhou.
///
/// # Examples
///
/// ```no_run
/// # async fn boot(pool: sqlx::PgPool) -> Result<(), daidalos_server::database::DatabaseError> {
/// daidalos_server::database::migrate(&pool).await?;
/// # Ok(())
/// # }
/// ```
pub async fn migrate(pool: &PgPool) -> Result<(), DatabaseError> {
    MIGRATOR.run(pool).await.map_err(DatabaseError::Migrate)
}

/// Confere que o pool entrega uma conexão que responde a `SELECT 1` dentro de `timeout`.
///
/// # Errors
///
/// [`DatabaseError::Ping`] quando o banco recusa ou o pool está fechado;
/// [`DatabaseError::PingTimeout`] quando passa do prazo.
///
/// # Examples
///
/// ```no_run
/// # async fn probe(pool: sqlx::PgPool) {
/// use std::time::Duration;
///
/// let answered = daidalos_server::database::ping(&pool, Duration::from_secs(2)).await;
/// assert!(answered.is_ok());
/// # }
/// ```
pub async fn ping(pool: &PgPool, timeout: Duration) -> Result<(), DatabaseError> {
    let query = sqlx::query("SELECT 1").execute(pool);
    match tokio::time::timeout(timeout, query).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(source)) => Err(DatabaseError::Ping(source)),
        Err(_) => Err(DatabaseError::PingTimeout { timeout }),
    }
}

/// Falha ao abrir o banco, ao migrar ou ao pingar.
#[derive(Debug, thiserror::Error)]
pub enum DatabaseError {
    /// O `SELECT 1` do ping falhou.
    #[error("Postgres did not answer SELECT 1: {0}")]
    Ping(#[source] sqlx::Error),
    /// O `SELECT 1` do ping não respondeu dentro do prazo.
    #[error("Postgres did not answer SELECT 1 within {timeout:?}")]
    PingTimeout {
        /// O prazo dado ao ping.
        timeout: Duration,
    },
    /// O Postgres não aceitou a conexão.
    #[error("could not connect to Postgres at {url}: {source}")]
    Connect {
        /// A URL tentada, com a senha trocada por `***`.
        url: String,
        /// O erro do driver.
        source: sqlx::Error,
    },
    /// Uma migração de `server/migrations/` falhou.
    #[error("could not apply the migrations of server/migrations: {0}")]
    Migrate(#[source] MigrateError),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrator_embeds_the_migrations_in_order() {
        let descriptions: Vec<_> = MIGRATOR
            .iter()
            .map(|migration| &*migration.description)
            .collect();
        assert_eq!(
            descriptions,
            [
                "create users and sessions",
                "add sessions persistent",
                "create library",
                "drop library"
            ]
        );
    }

    #[tokio::test]
    async fn unreachable_database_error_cites_the_redacted_url() {
        let url = DatabaseUrl::try_from(
            "postgres://daidalos:hunter2@daidalos-db.invalid:5432/daidalos".to_owned(),
        )
        .unwrap();
        let message = connect(&url).await.unwrap_err().to_string();
        assert!(
            message.contains("postgres://daidalos:***@daidalos-db.invalid:5432/daidalos"),
            "{message}"
        );
        assert!(!message.contains("hunter2"), "{message}");
    }

    #[test]
    fn ping_timeout_error_cites_the_deadline() {
        let error = DatabaseError::PingTimeout {
            timeout: Duration::from_secs(2),
        };
        assert_eq!(
            error.to_string(),
            "Postgres did not answer SELECT 1 within 2s"
        );
    }
}
