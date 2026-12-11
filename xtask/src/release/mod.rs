//! `release-version`, `release-notes`, `latest-json` e `stamp-version`: o que o
//! workflow de release usa. As tags são `vX.Y.Z`.

mod commit;
mod history;
mod manifest;
mod notes;
#[cfg(test)]
mod scratch;
mod stamp;
mod version;

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use time::OffsetDateTime;

use self::commit::ReleaseCommit;
use self::history::{GitHistory, ReleaseHistory};
use self::manifest::ReleaseManifest;
use self::version::ReleaseVersion;
use crate::mockup::workspace_root;

/// Os commits desde a última release e a versão dela.
struct Unreleased {
    last: Option<ReleaseVersion>,
    commits: Vec<ReleaseCommit>,
}

fn unreleased(history: &impl ReleaseHistory) -> Result<Unreleased> {
    let last = version::last_release(&history.tags()?);
    let tag = last.map(ReleaseVersion::tag);
    let messages = history.messages_since(tag.as_deref())?;
    let commits = messages
        .iter()
        .filter_map(|message| ReleaseCommit::parse(message))
        .collect();
    Ok(Unreleased { last, commits })
}

fn pending_version(history: &impl ReleaseHistory) -> Result<String> {
    let Unreleased { last, commits } = unreleased(history)?;
    let next = version::next_release(last, &commits);
    Ok(next.map_or_else(String::new, |version| version.to_string()))
}

fn pending_notes(history: &impl ReleaseHistory) -> Result<String> {
    Ok(notes::release_notes(&unreleased(history)?.commits))
}

fn repository_history() -> Result<GitHistory> {
    Ok(GitHistory {
        root: workspace_root()?,
    })
}

/// `release-version`: a próxima versão, ou vazio quando não há o que publicar.
pub(crate) fn release_version(args: &[String]) -> Result<String> {
    refuse_arguments("release-version", args)?;
    pending_version(&repository_history()?)
}

/// `release-notes`: as notas dos commits desde a última tag.
pub(crate) fn release_notes(args: &[String]) -> Result<String> {
    refuse_arguments("release-notes", args)?;
    pending_notes(&repository_history()?)
}

/// `latest-json <versão> <instalador> <sig>`: grava o manifesto do updater.
pub(crate) fn latest_json(args: &[String]) -> Result<PathBuf> {
    let [version, installer, signature] = args else {
        bail!("esperado `cargo xtask latest-json <versão> <instalador> <sig>`, veio {args:?}");
    };
    ReleaseManifest {
        version: ReleaseVersion::parse(version)?,
        notes: &pending_notes(&repository_history()?)?,
        published: now_to_the_second()?,
        repository: env!("CARGO_PKG_REPOSITORY"),
        installer: Path::new(installer),
        signature: Path::new(signature),
    }
    .write()
}

/// `stamp-version <versão>`: escreve a versão no `Cargo.toml` da raiz.
pub(crate) fn stamp_version(args: &[String]) -> Result<()> {
    let [version] = args else {
        bail!("esperado `cargo xtask stamp-version <versão>`, veio {args:?}");
    };
    let version = ReleaseVersion::parse(version)?;
    stamp::stamp_file(&workspace_root()?.join("Cargo.toml"), version)
}

fn refuse_arguments(task: &str, args: &[String]) -> Result<()> {
    if args.is_empty() {
        return Ok(());
    }
    bail!("`cargo xtask {task}` não recebe argumento, veio {args:?}");
}

fn now_to_the_second() -> Result<OffsetDateTime> {
    OffsetDateTime::now_utc()
        .replace_nanosecond(0)
        .context("zero nanossegundos é sempre um instante válido")
}

#[cfg(test)]
mod tests {
    use super::history::FakeHistory;
    use super::*;

    fn released_history() -> FakeHistory {
        FakeHistory {
            tags: vec!["v0.2.0", "nightly", "v0.1.0"],
            commits_since: vec![
                (Some("v0.1.0"), "feat: já publicado"),
                (Some("v0.2.0"), "fix(editor): borda"),
                (Some("v0.2.0"), "docs: contexto"),
            ],
        }
    }

    #[test]
    fn the_pending_version_counts_only_commits_after_the_last_tag() {
        assert_eq!(pending_version(&released_history()).unwrap(), "0.2.1");
    }

    #[test]
    fn the_pending_notes_list_only_commits_after_the_last_tag() {
        let notes = pending_notes(&released_history()).unwrap();
        assert_eq!(notes, "## Correções\n\n- **editor:** borda");
    }

    #[test]
    fn without_a_valid_tag_the_whole_history_asks_for_the_first_version() {
        let history = FakeHistory {
            tags: vec!["inicio"],
            commits_since: vec![(None, "feat: editor")],
        };
        assert_eq!(pending_version(&history).unwrap(), "0.1.0");
    }

    #[test]
    fn nothing_to_publish_prints_an_empty_version() {
        let history = FakeHistory {
            tags: vec!["v0.2.0"],
            commits_since: vec![(Some("v0.2.0"), "chore: ci")],
        };
        assert_eq!(pending_version(&history).unwrap(), "");
    }

    #[test]
    fn a_task_with_the_wrong_arguments_is_refused_naming_them() {
        let args = [String::from("0.2.0")];
        for error in [
            release_version(&args).unwrap_err(),
            release_notes(&args).unwrap_err(),
            latest_json(&args).unwrap_err(),
        ] {
            assert!(error.to_string().contains("0.2.0"), "{error}");
        }
        let error = stamp_version(&[]).unwrap_err().to_string();
        assert!(error.contains("stamp-version <versão>"), "{error}");
    }
}
