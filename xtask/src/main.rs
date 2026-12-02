//! `cargo xtask <tarefa>`: as ferramentas do repositório do Daidalos.

mod dev;
mod mockup;

use std::process::ExitCode;

/// Cada tarefa do xtask: o nome digitado e o que ela faz.
const TASKS: &[(&str, &str)] = &[
    (
        "dev",
        "sobe Postgres e Garage (compose), a API (log em target/dev/server.log) e o app (dx serve)",
    ),
    (
        "mockup",
        "<pasta das telas> [saída]: renderiza os *.mockup.rs com os componentes reais num index.html",
    ),
];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((task, task_args)) = args.split_first() else {
        print_usage();
        return ExitCode::SUCCESS;
    };
    match task.as_str() {
        "help" | "--help" | "-h" => {
            print_usage();
            ExitCode::SUCCESS
        }
        "dev" => report_done(dev::run(task_args)),
        "mockup" => report_outcome(mockup::run(task_args)),
        unknown => {
            report_unknown_task(unknown);
            ExitCode::FAILURE
        }
    }
}

#[expect(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "o xtask é uma CLI: o caminho gerado e o erro são a saída dela"
)]
fn report_outcome(outcome: anyhow::Result<std::path::PathBuf>) -> ExitCode {
    match outcome {
        Ok(path) => {
            println!("{}", path.display());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("erro: {error:#}");
            ExitCode::FAILURE
        }
    }
}

#[expect(
    clippy::print_stderr,
    reason = "o xtask é uma CLI: o erro vai para o terminal"
)]
fn report_done(outcome: anyhow::Result<()>) -> ExitCode {
    let Err(error) = outcome else {
        return ExitCode::SUCCESS;
    };
    eprintln!("erro: {error:#}");
    ExitCode::FAILURE
}

#[expect(
    clippy::print_stdout,
    reason = "o xtask é uma CLI: a ajuda é a saída dela"
)]
fn print_usage() {
    print!("{}", usage_text());
}

#[expect(
    clippy::print_stderr,
    reason = "o xtask é uma CLI: o erro vai para o terminal"
)]
fn report_unknown_task(unknown: &str) {
    eprintln!("tarefa desconhecida: {unknown:?}; esperado uma das listadas em `cargo xtask help`");
}

fn usage_text() -> String {
    let mut task_lines: Vec<String> = TASKS
        .iter()
        .map(|(name, summary)| format!("  {name:<12} {summary}"))
        .collect();
    if task_lines.is_empty() {
        task_lines.push(String::from("  (nenhuma ainda)"));
    }
    format!(
        "Uso: cargo xtask <tarefa>\n\nTarefas:\n{}\n",
        task_lines.join("\n")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_text_starts_with_the_invocation() {
        assert!(usage_text().starts_with("Uso: cargo xtask <tarefa>\n"));
    }

    #[test]
    fn usage_text_lists_every_task() {
        let text = usage_text();
        for (name, _) in TASKS {
            assert!(text.contains(name), "a ajuda não cita a tarefa {name}");
        }
    }
}
