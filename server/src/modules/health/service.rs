//! Pinga o banco e resume a saúde do serviço.

use std::time::Duration;

use daidalos_api::health::{DatabaseStatus, HealthResponse};
use sqlx::PgPool;

use crate::database::{self, DatabaseError};

/// Prazo do ping: um `/health` que pendura derruba o healthcheck do compose.
const PING_TIMEOUT: Duration = Duration::from_secs(2);

pub(super) async fn check(pool: &PgPool) -> HealthResponse {
    let ping = database::ping(pool, PING_TIMEOUT).await;
    HealthResponse::from_database(database_status(ping))
}

fn database_status(ping: Result<(), DatabaseError>) -> DatabaseStatus {
    let Err(error) = ping else {
        return DatabaseStatus::Ok;
    };
    tracing::warn!(%error, "health check: database unavailable");
    DatabaseStatus::Unavailable
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answered_ping_is_database_ok() {
        assert_eq!(database_status(Ok(())), DatabaseStatus::Ok);
    }

    #[test]
    fn timed_out_ping_is_database_unavailable() {
        let ping = Err(DatabaseError::PingTimeout {
            timeout: PING_TIMEOUT,
        });
        assert_eq!(database_status(ping), DatabaseStatus::Unavailable);
    }
}
