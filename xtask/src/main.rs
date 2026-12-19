//! `cargo xtask <tarefa>`: as ferramentas do repositório do Daidalos.

mod dev;
mod installer_art;
mod mockup;
mod opening_art;
mod release;

use std::process::ExitCode;

/// Cada tarefa do xtask: o nome digitado e o que ela faz.
const TASKS: &[(&str, &str)] = &[
    ("dev", "roda o app em desenvolvimento (dx serve)"),
    (
        "mockup",
        "<pasta das telas> [saída]: renderiza os *.mockup.rs com os componentes reais num index.html",
    ),
    (
        "installer-art",
        "grava a marca do instalador (BMP) em app/installer/art/",
    ),
    (
        "opening-art",
        "grava os sprites de porta e janela em app/assets/openings/",
    ),
    (
        "release-version",
        "a próxima versão pelos commits desde a última tag (vazio: nada a publicar)",
    ),
    ("release-notes", "as notas dos commits desde a última tag"),
    (
        "latest-json",
        "<versão> <instalador> <sig>: grava o manifesto do updater ao lado do instalador",
    ),
    (
        "stamp-version",
        "<versão>: carimba a versão no Cargo.toml da raiz",
    ),
];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((task, task_args)) = args.split_first() else {
        print_usage();
        return ExitCode::SUCCESS;
    };
    run_task(task, task_args)
}

fn run_task(task: &str, task_args: &[String]) -> ExitCode {
    match task {
        "help" | "--help" | "-h" => {
            print_usage();
            ExitCode::SUCCESS
        }
        "dev" => report_done(dev::run(task_args)),
        "mockup" => report_outcome(mockup::run(task_args)),
        "installer-art" => report_done(installer_art::run(task_args)),
        "opening-art" => report_done(opening_art::run(task_args)),
        "release-version" => report_text(release::release_version(task_args)),
        "release-notes" => report_text(release::release_notes(task_args)),
        "latest-json" => report_outcome(release::latest_json(task_args)),
        "stamp-version" => report_done(release::stamp_version(task_args)),
        unknown => {
            report_unknown_task(unknown);
            ExitCode::FAILURE
        }
    }
}

/// Imprime o texto da tarefa; texto vazio não imprime nem a quebra de linha.
#[expect(
    clippy::print_stdout,
    reason = "o xtask é uma CLI: o texto é a saída dela"
)]
fn report_text(outcome: anyhow::Result<String>) -> ExitCode {
    match outcome {
        Ok(text) => {
            if !text.is_empty() {
                println!("{text}");
            }
            ExitCode::SUCCESS
        }
        Err(error) => report_done(Err(error)),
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
        .map(|(name, summary)| format!("  {name:<16} {summary}"))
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
