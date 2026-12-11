//! `cargo xtask dev`: o app em desenvolvimento num comando só.
//!
//! O app guarda tudo na máquina, então não há o que subir antes: roda o
//! `dx serve` do app no terminal.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::mockup::workspace_root;

const APP_ARGS: [&str; 3] = ["serve", "-p", "daidalos-app"];

/// Roda o `dx serve` do app até ele terminar.
pub(crate) fn run(args: &[String]) -> Result<()> {
    if let Some(extra) = args.first() {
        bail!("`cargo xtask dev` não recebe argumentos, veio {extra:?}");
    }
    run_to_end(&workspace_root()?, "dx", &APP_ARGS)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_extra_argument_is_refused_before_anything_runs() {
        let error = run(&["--release".to_owned()]).unwrap_err().to_string();
        assert!(error.contains("--release"), "{error}");
    }

    #[test]
    fn a_program_that_fails_is_reported_with_its_command_line() {
        let cargo = env!("CARGO");
        let root = workspace_root().unwrap();
        let error = run_to_end(&root, cargo, &["--definitely-not-a-flag"])
            .unwrap_err()
            .to_string();
        assert!(error.contains("--definitely-not-a-flag"), "{error}");
        assert!(error.contains("saiu com"), "{error}");
    }

    #[test]
    fn a_program_that_is_not_installed_is_named_in_the_error() {
        let root = workspace_root().unwrap();
        let error = run_to_end(&root, "daidalos-no-such-program", &[])
            .unwrap_err()
            .to_string();
        assert!(error.contains("daidalos-no-such-program"), "{error}");
    }
}
