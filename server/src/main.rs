//! Binário do servidor do Daidalos: sem argumentos monta a configuração, o
//! banco e o router e sobe a API; `user create` cria uma conta.

use std::io::Write;
use std::net::SocketAddr;
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{Context, anyhow};
use daidalos_server::app::{AppPorts, AppState, build_router, seed_initial_admin};
use daidalos_server::cli::{CliCommand, NewAccount, TerminalPasswordPrompt, run_create_user};
use daidalos_server::config::{LayeredEnv, LogFilter, ProcessEnv, ServerConfig};
use daidalos_server::database;
use daidalos_server::modules::trash::spawn_trash_purge;
use daidalos_server::modules::users::InitialAdminOutcome;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

const USAGE_EXIT_CODE: u8 = 2;
const DOTENV_PATH: &str = ".env";
/// Constante, sem env var: vira configuração só se o uso pedir.
const TRASH_PURGE_INTERVAL: Duration = Duration::from_secs(3600);

#[tokio::main]
async fn main() -> anyhow::Result<ExitCode> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = match CliCommand::parse(&args) {
        Ok(command) => command,
        Err(usage) => {
            writeln!(std::io::stderr(), "{usage}")?;
            return Ok(ExitCode::from(USAGE_EXIT_CODE));
        }
    };
    let env = LayeredEnv::from_path(ProcessEnv, Path::new(DOTENV_PATH))?;
    let config = ServerConfig::from_env(&env)?;
    match command {
        CliCommand::Serve => serve(config).await?,
        CliCommand::CreateUser { username, admin } => {
            create_user(&config, &username, admin).await?;
        }
    }
    Ok(ExitCode::SUCCESS)
}

async fn create_user(config: &ServerConfig, username: &str, admin: bool) -> anyhow::Result<()> {
    let account = NewAccount::from_flag(username, admin);
    let mut stdout = std::io::stdout();
    run_create_user(
        &config.database_url,
        &account,
        &TerminalPasswordPrompt,
        &mut stdout,
    )
    .await?;
    Ok(())
}

async fn serve(config: ServerConfig) -> anyhow::Result<()> {
    init_tracing(&config.log_filter)?;
    let pool = database::connect(&config.database_url).await?;
    database::migrate(&pool).await?;
    let ports = AppPorts::production();
    let clock = ports.clock.clone();
    if let Some(admin) = &config.initial_admin {
        let outcome = seed_initial_admin(&pool, &ports, admin)
            .await
            .context("could not create the initial admin from DAIDALOS_ADMIN_USERNAME")?;
        log_initial_admin(&outcome);
    }
    let state =
        AppState::new(pool, ports).context("could not build the login decoy password hash")?;
    let purge = spawn_trash_purge(state.trash.clone(), clock, TRASH_PURGE_INTERVAL);
    let served = listen(config.bind_addr, state).await;
    purge.abort();
    served
}

async fn listen(addr: SocketAddr, state: AppState) -> anyhow::Result<()> {
    let listener = TcpListener::bind(addr)
        .await
        .with_context(|| format!("could not listen on {addr}"))?;
    let router = build_router(state).into_make_service_with_connect_info::<SocketAddr>();
    log_listening(addr);
    axum::serve(listener, router)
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
fn log_listening(addr: SocketAddr) {
    tracing::info!(%addr, "listening");
}

fn log_initial_admin(outcome: &InitialAdminOutcome) {
    let result = match outcome {
        InitialAdminOutcome::Created(_) => "created",
        InitialAdminOutcome::AlreadyExists(_) => "already exists, left untouched",
    };
    log_initial_admin_result(outcome.username().as_str(), result);
}

fn log_initial_admin_result(username: &str, result: &str) {
    tracing::info!(username, result, "initial admin");
}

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
