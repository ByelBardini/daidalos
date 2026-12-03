//! O cliente HTTP do app (`reqwest`) e a parte da tradução da resposta que não
//! depende da rota: sem resposta é `Offline`; erro antes da resposta ou corpo
//! fora do contrato é `Unexpected`. O status de cada rota fica com quem chama.

use std::fmt;
use std::time::Duration;

use reqwest::{Client, RequestBuilder, Response};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

/// O cliente HTTP não subiu (TLS ou configuração).
#[derive(Debug, thiserror::Error)]
#[error("http client must build with rustls and a {timeout_secs} s timeout: {source}")]
pub struct HttpClientBuildError {
    timeout_secs: u64,
    source: reqwest::Error,
}

/// Falha que nasce antes do status da rota importar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TransportFailure {
    /// Conexão recusada, DNS ou tempo esgotado.
    Offline,
    /// Erro antes da resposta ou corpo fora do contrato.
    Unexpected,
}

/// O cliente com o tempo de 10 s por requisição, o mesmo para todas as portas.
pub(super) fn build_http_client() -> Result<Client, HttpClientBuildError> {
    Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .build()
        .map_err(|source| HttpClientBuildError {
            timeout_secs: REQUEST_TIMEOUT.as_secs(),
            source,
        })
}

/// Envia e devolve a resposta com qualquer status; só a falta de resposta falha.
pub(super) async fn send_request(request: RequestBuilder) -> Result<Response, TransportFailure> {
    request
        .send()
        .await
        .map_err(|error| transport_failure(&error))
}

/// Traduz a falha de ler o corpo JSON de uma resposta 2xx.
pub(super) fn body_failure(error: &reqwest::Error) -> TransportFailure {
    if error.is_timeout() {
        return TransportFailure::Offline;
    }
    unexpected("answer outside the contract", error)
}

/// Registra a resposta fora do contrato e devolve `Unexpected`.
pub(super) fn unexpected(context: &'static str, detail: &dyn fmt::Display) -> TransportFailure {
    tracing::warn!(%detail, context, "server call failed");
    TransportFailure::Unexpected
}

fn transport_failure(error: &reqwest::Error) -> TransportFailure {
    if error.is_connect() || error.is_timeout() {
        log_unreachable(error);
        return TransportFailure::Offline;
    }
    unexpected("request failed before an answer", error)
}

// Cada macro do `tracing` expande em vários ramos; uma macro por função mantém quem
// chama abaixo do limite de complexidade cognitiva no Clippy do workspace.
fn log_unreachable(error: &reqwest::Error) {
    tracing::debug!(%error, "server unreachable");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{CannedHttpServer, closed_server_url};

    #[tokio::test]
    async fn any_status_is_a_response() {
        let server = CannedHttpServer::answering("500 Internal Server Error", "{}").await;
        let client = build_http_client().unwrap();
        let response = send_request(client.get(server.url().endpoint("/x")))
            .await
            .unwrap();
        assert_eq!(response.status().as_u16(), 500);
    }

    #[tokio::test]
    async fn closed_port_is_offline() {
        let client = build_http_client().unwrap();
        let request = client.get(closed_server_url().endpoint("/x"));
        assert_eq!(
            send_request(request).await.unwrap_err(),
            TransportFailure::Offline
        );
    }

    #[test]
    fn unexpected_is_unexpected() {
        assert_eq!(unexpected("test", &"detail"), TransportFailure::Unexpected);
    }
}
