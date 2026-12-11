//! Leitura de uma mensagem de commit no padrão `tipo(escopo)!: descrição`.

/// Tipo de commit que entra numa release; os outros são `Other`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CommitKind {
    Feat,
    Fix,
    Perf,
    Other,
}

/// Um commit no padrão do repositório.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReleaseCommit {
    pub(crate) kind: CommitKind,
    pub(crate) scope: Option<String>,
    pub(crate) description: String,
    pub(crate) breaking: bool,
}

impl ReleaseCommit {
    /// `None` para mensagem fora do padrão (merges, reverts do git).
    pub(crate) fn parse(message: &str) -> Option<Self> {
        let (header, body) = message.split_once('\n').unwrap_or((message, ""));
        let (prefix, description) = header.split_once(':')?;
        let description = description.trim();
        let (prefix, bang) = prefix
            .strip_suffix('!')
            .map_or((prefix, false), |rest| (rest, true));
        let (kind, scope) = split_scope(prefix)?;
        (!description.is_empty()).then(|| Self {
            kind: CommitKind::from_prefix(kind),
            scope: scope.map(String::from),
            description: String::from(description),
            breaking: bang || body.lines().any(is_breaking_footer),
        })
    }
}

impl CommitKind {
    fn from_prefix(prefix: &str) -> Self {
        match prefix {
            "feat" => Self::Feat,
            "fix" => Self::Fix,
            "perf" => Self::Perf,
            _ => Self::Other,
        }
    }
}

/// `tipo` ou `tipo(escopo)`; `None` quando o tipo não é uma palavra minúscula.
fn split_scope(prefix: &str) -> Option<(&str, Option<&str>)> {
    let (kind, scope) = match prefix.split_once('(') {
        Some((kind, rest)) => (kind, Some(rest.strip_suffix(')')?)),
        None => (prefix, None),
    };
    let is_word = !kind.is_empty() && kind.bytes().all(|byte| byte.is_ascii_lowercase());
    is_word.then_some((kind, scope))
}

fn is_breaking_footer(line: &str) -> bool {
    line.starts_with("BREAKING CHANGE:") || line.starts_with("BREAKING-CHANGE:")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scoped_commit_splits_into_kind_scope_and_description() {
        let commit = ReleaseCommit::parse("feat(editor): pincel de chão\n\ncorpo");
        assert_eq!(
            commit,
            Some(ReleaseCommit {
                kind: CommitKind::Feat,
                scope: Some(String::from("editor")),
                description: String::from("pincel de chão"),
                breaking: false,
            })
        );
    }

    #[test]
    fn a_breaking_footer_marks_the_commit_as_breaking() {
        for footer in ["BREAKING CHANGE: x", "BREAKING-CHANGE: x"] {
            let commit = ReleaseCommit::parse(&format!("fix: a\n\n{footer}")).unwrap();
            assert!(commit.breaking, "{footer:?}");
        }
    }

    #[test]
    fn a_breaking_mention_in_the_middle_of_a_line_is_not_a_footer() {
        let commit = ReleaseCommit::parse("fix: a\n\nnão é BREAKING CHANGE: x").unwrap();
        assert!(!commit.breaking);
    }

    #[test]
    fn a_message_outside_the_pattern_is_ignored() {
        for message in [
            "Merge pull request #14",
            "ajusta a borda",
            "feat:",
            "feat(editor) sem dois pontos",
            "",
        ] {
            assert_eq!(ReleaseCommit::parse(message), None, "{message:?}");
        }
    }
}
