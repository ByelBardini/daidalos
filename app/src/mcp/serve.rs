//! Atende um cliente MCP até a entrada fechar ou o `lifetime` pedir a saída.

use std::sync::Arc;

use rmcp::ServiceExt;
use rmcp::service::RoleServer;
use rmcp::transport::{IntoTransport, stdio};

use super::server::DaidalosServer;
use super::{McpPorts, lifetime};
use crate::services::LocalDatabaseError;

/// Por que o servidor MCP não subiu ou caiu.
///
/// # Examples
///
/// ```
/// use daidalos_app::mcp::McpError;
///
/// assert!(McpError::NoDataDir.to_string().contains("user data directory"));
/// ```
#[derive(Debug, thiserror::Error)]
pub enum McpError {
    /// O sistema não informou a pasta de dados do usuário.
    #[error("cannot locate the data folder: expected a user data directory, got none")]
    NoDataDir,
    /// Os mapas ainda estão na pasta antiga: quem os move é o app com janela.
    #[error(
        "the maps are still in the old AppData folder, expected them in .daidalos: open the Daidalos app once, then reconnect"
    )]
    LibraryNotMoved,
    /// O banco local não abriu.
    #[error(transparent)]
    Database(#[from] LocalDatabaseError),
    /// A conversa com o cliente falhou.
    #[error("MCP session failed, expected an initialize request and a live client: {reason}")]
    Session {
        /// O que o protocolo relatou.
        reason: String,
    },
}

fn session_failed(error: impl std::fmt::Display) -> McpError {
    McpError::Session {
        reason: error.to_string(),
    }
}

/// Atende pelo stdio do processo.
///
/// # Errors
///
/// [`McpError::Session`] se o protocolo falhar.
///
/// # Examples
///
/// ```no_run
/// # async fn start(ports: daidalos_app::mcp::McpPorts) -> Result<(), daidalos_app::mcp::McpError> {
/// daidalos_app::mcp::run(ports).await?;
/// # Ok(())
/// # }
/// ```
pub async fn run(ports: McpPorts) -> Result<(), McpError> {
    serve(ports, stdio()).await
}

/// Atende por um transporte qualquer (os testes usam um duplex em memória).
/// Quando o `lifetime` pede a saída, a chamada em andamento termina antes.
///
/// # Errors
///
/// [`McpError::Session`] se o protocolo falhar.
///
/// # Examples
///
/// ```no_run
/// # async fn start(ports: daidalos_app::mcp::McpPorts) -> Result<(), daidalos_app::mcp::McpError> {
/// let (client, server) = tokio::io::duplex(65_536);
/// tokio::spawn(daidalos_app::mcp::serve(ports, server));
/// # drop(client);
/// # Ok(())
/// # }
/// ```
pub async fn serve<T, E, A>(ports: McpPorts, transport: T) -> Result<(), McpError>
where
    T: IntoTransport<RoleServer, E, A> + Send + 'static,
    E: std::error::Error + Send + Sync + 'static,
{
    let server = DaidalosServer::new(Arc::new(ports));
    let ports = server.ports.clone();
    serve_until(server, transport, lifetime::stop_requested(&ports)).await
}

async fn serve_until<T, E, A>(
    server: DaidalosServer,
    transport: T,
    stop: impl Future<Output = ()>,
) -> Result<(), McpError>
where
    T: IntoTransport<RoleServer, E, A> + Send + 'static,
    E: std::error::Error + Send + Sync + 'static,
{
    let running = server.running_calls();
    tokio::pin!(stop);
    let service = tokio::select! {
        biased;
        () = &mut stop => return Ok(()),
        started = server.serve(transport) => started.map_err(session_failed)?,
    };
    let cancel = service.cancellation_token();
    let session = service.waiting();
    tokio::pin!(session);
    tokio::select! {
        ended = &mut session => ended.map(drop).map_err(session_failed),
        () = &mut stop => {
            // Espera as chamadas em andamento e segura as novas até sair.
            let _finished = running.write().await;
            cancel.cancel();
            session.await.map(drop).map_err(session_failed)
        }
    }
}

#[cfg(test)]
mod tests;
