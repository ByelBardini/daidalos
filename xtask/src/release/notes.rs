//! As notas da release, em Markdown, a partir dos commits.

use super::commit::{CommitKind, ReleaseCommit};

const SECTIONS: [(CommitKind, &str); 3] = [
    (CommitKind::Feat, "Novidades"),
    (CommitKind::Fix, "Correções"),
    (CommitKind::Perf, "Desempenho"),
];

/// Uma seção por tipo com `feat`, `fix` ou `perf`; vazio quando não há nenhum.
pub(crate) fn release_notes(commits: &[ReleaseCommit]) -> String {
    let sections: Vec<String> = SECTIONS
        .iter()
        .filter_map(|(kind, title)| section(commits, *kind, title))
        .collect();
    sections.join("\n\n")
}

fn section(commits: &[ReleaseCommit], kind: CommitKind, title: &str) -> Option<String> {
    let lines: Vec<String> = commits
        .iter()
        .filter(|commit| commit.kind == kind)
        .map(note_line)
        .collect();
    (!lines.is_empty()).then(|| format!("## {title}\n\n{}", lines.join("\n")))
}

fn note_line(commit: &ReleaseCommit) -> String {
    let description = &commit.description;
    commit.scope.as_ref().map_or_else(
        || format!("- {description}"),
        |scope| format!("- **{scope}:** {description}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notes_for(messages: &[&str]) -> String {
        let commits: Vec<ReleaseCommit> = messages
            .iter()
            .filter_map(|message| ReleaseCommit::parse(message))
            .collect();
        release_notes(&commits)
    }

    #[test]
    fn notes_group_features_fixes_and_speedups_leaving_the_rest_out() {
        let notes = notes_for(&[
            "fix(editor): borda",
            "docs: contexto",
            "feat: aviso de versão",
            "chore!: banco",
            "perf(core): render",
            "feat(app): instalador",
        ]);
        assert_eq!(
            notes,
            "## Novidades\n\n- aviso de versão\n- **app:** instalador\n\n\
             ## Correções\n\n- **editor:** borda\n\n\
             ## Desempenho\n\n- **core:** render"
        );
    }

    #[test]
    fn a_kind_without_commits_has_no_section() {
        assert_eq!(notes_for(&["fix: a"]), "## Correções\n\n- a");
    }
}
