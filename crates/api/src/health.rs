//! `GET /health`: se o serviço e o banco respondem.

use serde::{Deserialize, Serialize};

/// Corpo do `GET /health`. O `status` é derivado das dependências: só fica
/// `ok` quando todas respondem.
///
/// # Examples
///
/// ```
/// use daidalos_api::health::{DatabaseStatus, HealthResponse, HealthStatus};
///
/// let response = HealthResponse::from_database(DatabaseStatus::Unavailable);
/// assert_eq!(response.status, HealthStatus::Degraded);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HealthResponse {
    /// Resumo: `ok` ou `degraded`.
    pub status: HealthStatus,
    /// Se o Postgres respondeu ao ping.
    pub database: DatabaseStatus,
}

impl HealthResponse {
    /// Monta a resposta a partir do estado do banco, derivando o `status`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_api::health::{DatabaseStatus, HealthResponse, HealthStatus};
    ///
    /// let response = HealthResponse::from_database(DatabaseStatus::Ok);
    /// assert_eq!(response.status, HealthStatus::Ok);
    /// ```
    #[must_use]
    pub const fn from_database(database: DatabaseStatus) -> Self {
        let status = match database {
            DatabaseStatus::Ok => HealthStatus::Ok,
            DatabaseStatus::Unavailable => HealthStatus::Degraded,
        };
        Self { status, database }
    }
}

/// Resumo da saúde do serviço.
///
/// # Examples
///
/// ```
/// use daidalos_api::health::HealthStatus;
///
/// assert_ne!(HealthStatus::Ok, HealthStatus::Degraded);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HealthStatus {
    /// Todas as dependências respondem.
    Ok,
    /// Alguma dependência não respondeu; o serviço não atende pedidos de dado.
    Degraded,
}

/// Estado do Postgres visto pelo `/health`.
///
/// # Examples
///
/// ```
/// use daidalos_api::health::DatabaseStatus;
///
/// assert_ne!(DatabaseStatus::Ok, DatabaseStatus::Unavailable);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DatabaseStatus {
    /// O banco respondeu ao ping dentro do prazo.
    Ok,
    /// O banco recusou, caiu ou passou do prazo.
    Unavailable,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn healthy_response_serializes_as_ok_ok() {
        let json = serde_json::to_string(&HealthResponse::from_database(DatabaseStatus::Ok));
        assert_eq!(json.unwrap(), r#"{"status":"ok","database":"ok"}"#);
    }

    #[test]
    fn unavailable_database_serializes_as_degraded() {
        let response = HealthResponse::from_database(DatabaseStatus::Unavailable);
        let json = serde_json::to_string(&response).unwrap();
        assert_eq!(json, r#"{"status":"degraded","database":"unavailable"}"#);
    }

    #[test]
    fn deserialize_refuses_unknown_field() {
        let refused = serde_json::from_str::<HealthResponse>(
            r#"{"status":"ok","database":"ok","storage":"ok"}"#,
        );
        let message = refused.unwrap_err().to_string();
        assert!(message.contains("unknown field `storage`"), "{message}");
    }

    #[test]
    fn deserialize_reads_the_serialized_form_back() {
        let parsed: HealthResponse =
            serde_json::from_str(r#"{"status":"degraded","database":"unavailable"}"#).unwrap();
        assert_eq!(
            parsed,
            HealthResponse::from_database(DatabaseStatus::Unavailable)
        );
    }
}
