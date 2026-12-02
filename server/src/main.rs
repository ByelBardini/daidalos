//! Binário do servidor do Daidalos: monta a configuração, o banco e o router, e
//! sobe a API.

use anyhow::{Context, anyhow};
use daidalos_server::app::{AppState, build_router};
use daidalos_server::config::{LogFilter, ProcessEnv, ServerConfig};
use daidalos_server::database;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let config = ServerConfig::from_env(&ProcessEnv)?;
    init_tracing(&config.log_filter)?;
    let pool = database::connect(&config.database_url).await?;
    database::migrate(&pool).await?;
    let listener = TcpListener::bind(config.bind_addr)
        .await
        .with_context(|| format!("could not listen on {}", config.bind_addr))?;
    tracing::info!(addr = %config.bind_addr, "listening");
    axum::serve(listener, build_router(AppState { pool }))
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("the HTTP server stopped with an error")
}

fn init_tracing(filter: &LogFilter) -> anyhow::Result<()> {
    let env_filter = EnvFilter::try_new(filter.as_str()).with_context(|| {
        format!(
            "RUST_LOG must be a tracing filter, got {:?}",
            filter.as_str()
        )
    })?;
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(env_filter)
        .try_init()
        .map_err(|error| anyhow!("could not install the JSON log subscriber: {error}"))
}

async fn shutdown_signal() {
    tokio::select! {
        () = ctrl_c() => {}
        () = terminate() => {}
    }
    log_shutdown();
}

// O log mora em funções próprias: a expansão dos macros do `tracing` estoura o
// `cognitive_complexity` de quem também tem `select!` ou `match`.
fn log_shutdown() {
    tracing::info!("shutdown signal received, draining requests");
}

fn log_signal_error(signal: &str, error: &std::io::Error) {
    tracing::error!(%error, signal, "could not listen for the shutdown signal");
}

/// Sem como ouvir o sinal, espera para sempre: desligar na hora derrubaria a API no boot.
async fn ctrl_c() {
    let Err(error) = tokio::signal::ctrl_c().await else {
        return;
    };
    log_signal_error("Ctrl+C", &error);
    std::future::pending::<()>().await;
}

#[cfg(unix)]
async fn terminate() {
    use tokio::signal::unix::{SignalKind, signal};
    let mut sigterm = match signal(SignalKind::terminate()) {
        Ok(sigterm) => sigterm,
        Err(error) => {
            log_signal_error("SIGTERM", &error);
            return std::future::pending::<()>().await;
        }
    };
    sigterm.recv().await;
}

#[cfg(not(unix))]
async fn terminate() {
    std::future::pending::<()>().await;
}
