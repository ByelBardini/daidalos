//! `cargo xtask dev`: o ambiente de desenvolvimento num comando só.
//!
//! Cria o `.env` a partir do `.env.example` se ele não existe, sobe o Postgres e
//! o Garage do compose (esperando ficarem saudáveis), compila e liga a API com o
//! log em `target/dev/server.log` e roda o `dx serve` do app no terminal. Quando
//! o `dx` termina, a API é derrubada; os containers ficam de pé.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use anyhow::{Context, Result, bail};

use crate::mockup::workspace_root;

const COMPOSE_UP_ARGS: [&str; 6] = [
    "compose",
    "-f",
    "infra/compose/compose.yaml",
    "up",
    "-d",
    "--wait",
];
const SERVER_BUILD_ARGS: [&str; 3] = ["build", "-p", "daidalos-server"];
const APP_ARGS: [&str; 3] = ["serve", "-p", "daidalos-app"];
const SERVER_LOG: &str = "target/dev/server.log";

/// Roda o ambiente até o `dx serve` terminar.
pub(crate) fn run(args: &[String]) -> Result<()> {
    if let Some(extra) = args.first() {
        bail!("`cargo xtask dev` não recebe argumentos, veio {extra:?}");
    }
    let root = workspace_root()?;
    prepare_dotenv(&root)?;
    run_to_end(&root, "docker", &COMPOSE_UP_ARGS)?;
    run_to_end(&root, &cargo(), &SERVER_BUILD_ARGS)?;
    let mut server = spawn_server(&root)?;
    let app = run_to_end(&root, "dx", &APP_ARGS);
    let server_stopped_early = stop(&mut server);
    if server_stopped_early {
        bail!("a API parou antes do app; o motivo está em {SERVER_LOG}");
    }
    app
}

/// O que fazer com o `.env` da raiz antes de subir a API.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DotenvAction {
    Keep,
    CopyExample,
    MissingExample,
}

fn dotenv_action(has_env: bool, has_example: bool) -> DotenvAction {
    match (has_env, has_example) {
        (true, _) => DotenvAction::Keep,
        (false, true) => DotenvAction::CopyExample,
        (false, false) => DotenvAction::MissingExample,
    }
}

fn prepare_dotenv(root: &Path) -> Result<()> {
    let (env, example) = (root.join(".env"), root.join(".env.example"));
    match dotenv_action(env.is_file(), example.is_file()) {
        DotenvAction::Keep => Ok(()),
        DotenvAction::CopyExample => copy_example(&example, &env),
        DotenvAction::MissingExample => {
            bail!("sem .env nem .env.example em {}", root.display())
        }
    }
}

fn copy_example(example: &Path, env: &Path) -> Result<()> {
    fs::copy(example, env).with_context(|| {
        format!(
            "não consegui copiar {} para {}",
            example.display(),
            env.display()
        )
    })?;
    announce(&format!(
        "criei {} a partir do .env.example: troque DAIDALOS_ADMIN_PASSWORD antes de usar de verdade",
        env.display()
    ));
    Ok(())
}

/// O `cargo` que rodou o xtask (o `CARGO` que ele exporta), ou o do PATH.
fn cargo() -> String {
    std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned())
}

fn run_to_end(root: &Path, program: &str, args: &[&str]) -> Result<()> {
    let status = Command::new(program)
        .args(args)
        .current_dir(root)
        .status()
        .with_context(|| format!("não consegui rodar {program}: está instalado e no PATH?"))?;
    if !status.success() {
        bail!("`{program} {}` saiu com {status}", args.join(" "));
    }
    Ok(())
}

fn server_binary(root: &Path) -> PathBuf {
    root.join("target")
        .join("debug")
        .join(format!("daidalos-server{}", std::env::consts::EXE_SUFFIX))
}

/// A API direto do executável (não por `cargo run`): matar o `cargo` no
/// Windows deixaria o server órfão segurando a porta.
fn spawn_server(root: &Path) -> Result<Child> {
    let log_path = root.join(SERVER_LOG);
    if let Some(dir) = log_path.parent() {
        fs::create_dir_all(dir).with_context(|| format!("não consegui criar {}", dir.display()))?;
    }
    let log = File::create(&log_path)
        .with_context(|| format!("não consegui criar {}", log_path.display()))?;
    let server = Command::new(server_binary(root))
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log)
        .spawn()
        .with_context(|| format!("não consegui ligar {}", server_binary(root).display()))?;
    announce(&format!("API ligada; log em {}", log_path.display()));
    Ok(server)
}

/// Derruba a API; diz se ela já tinha parado sozinha com erro.
fn stop(server: &mut Child) -> bool {
    if let Ok(Some(status)) = server.try_wait() {
        return !status.success();
    }
    let _ = server.kill();
    let _ = server.wait();
    false
}

#[expect(
    clippy::print_stderr,
    reason = "o xtask é uma CLI: o andamento vai para o terminal"
)]
fn announce(message: &str) {
    eprintln!("xtask dev: {message}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_dotenv_is_kept() {
        assert_eq!(dotenv_action(true, true), DotenvAction::Keep);
        assert_eq!(dotenv_action(true, false), DotenvAction::Keep);
    }

    #[test]
    fn missing_dotenv_is_copied_from_the_example() {
        assert_eq!(dotenv_action(false, true), DotenvAction::CopyExample);
    }

    #[test]
    fn without_either_file_there_is_nothing_to_copy() {
        assert_eq!(dotenv_action(false, false), DotenvAction::MissingExample);
    }

    #[test]
    fn compose_waits_for_healthy_containers_in_the_background() {
        let args = COMPOSE_UP_ARGS.join(" ");
        assert_eq!(args, "compose -f infra/compose/compose.yaml up -d --wait");
    }

    #[test]
    fn the_server_binary_lives_in_the_debug_target() {
        let path = server_binary(Path::new("raiz"));
        let expected = format!("daidalos-server{}", std::env::consts::EXE_SUFFIX);
        assert!(path.ends_with(Path::new("target").join("debug").join(expected)));
    }

    #[test]
    fn extra_arguments_are_refused_citing_them() {
        let error = run(&["--release".to_owned()]).unwrap_err().to_string();
        assert!(error.contains("--release"), "{error}");
    }

    #[test]
    fn a_server_that_already_failed_is_reported() {
        let mut failed = Command::new(cargo())
            .arg("--definitely-not-a-flag")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        failed.wait().unwrap();
        assert!(stop(&mut failed));
    }
}
