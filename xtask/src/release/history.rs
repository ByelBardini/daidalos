//! O histórico do git que a release lê: tags e mensagens de commit.

use std::path::PathBuf;
use std::process::Command;

use anyhow::{Context, Result, ensure};

/// Porta do git; o fake dos testes é [`FakeHistory`].
pub(crate) trait ReleaseHistory {
    /// As tags alcançáveis a partir do `HEAD`.
    fn tags(&self) -> Result<Vec<String>>;

    /// Mensagens completas dos commits (sem merges) depois de `tag`; sem tag, todos.
    fn messages_since(&self, tag: Option<&str>) -> Result<Vec<String>>;
}

/// O git do repositório em `root`.
pub(crate) struct GitHistory {
    pub(crate) root: PathBuf,
}

impl GitHistory {
    fn read(&self, args: &[&str]) -> Result<String> {
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.root)
            .args(args)
            .output()
            .context("não rodei o git; esperado ele no PATH")?;
        ensure!(
            output.status.success(),
            "git {args:?} falhou: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
        String::from_utf8(output.stdout).context("a saída do git não é UTF-8")
    }
}

impl ReleaseHistory for GitHistory {
    fn tags(&self) -> Result<Vec<String>> {
        let listing = self.read(&["tag", "--merged", "HEAD"])?;
        Ok(listing.lines().map(String::from).collect())
    }

    fn messages_since(&self, tag: Option<&str>) -> Result<Vec<String>> {
        let range = tag.map_or_else(|| String::from("HEAD"), |tag| format!("{tag}..HEAD"));
        let log = self.read(&["log", "--no-merges", "--format=%B%x00", &range])?;
        Ok(split_messages(&log))
    }
}

fn split_messages(log: &str) -> Vec<String> {
    log.split('\0')
        .map(str::trim)
        .filter(|message| !message.is_empty())
        .map(String::from)
        .collect()
}

#[cfg(test)]
pub(crate) struct FakeHistory {
    pub(crate) tags: Vec<&'static str>,
    /// Cada commit com a tag a partir da qual ele é novo.
    pub(crate) commits_since: Vec<(Option<&'static str>, &'static str)>,
}

#[cfg(test)]
impl ReleaseHistory for FakeHistory {
    fn tags(&self) -> Result<Vec<String>> {
        Ok(self.tags.iter().copied().map(String::from).collect())
    }

    fn messages_since(&self, tag: Option<&str>) -> Result<Vec<String>> {
        Ok(self
            .commits_since
            .iter()
            .filter(|(since, _)| *since == tag)
            .map(|(_, message)| String::from(*message))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_log_splits_on_nul_into_whole_messages() {
        let messages = split_messages("feat: a\n\ncorpo\n\0\nfix: b\n\0\n");
        assert_eq!(messages, ["feat: a\n\ncorpo", "fix: b"]);
    }

    #[test]
    fn an_unknown_revision_is_reported_with_the_git_command() {
        let history = GitHistory {
            root: crate::mockup::workspace_root().unwrap(),
        };
        let error = history.messages_since(Some("v-nao-existe")).unwrap_err();
        assert!(error.to_string().contains("v-nao-existe..HEAD"), "{error}");
    }
}
