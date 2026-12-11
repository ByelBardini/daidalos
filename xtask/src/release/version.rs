//! A versão `X.Y.Z` e a regra que escolhe a próxima release.

use std::fmt;

use anyhow::{Result, bail};

use super::commit::{CommitKind, ReleaseCommit};

/// A primeira release, quando ainda não há tag.
const FIRST_VERSION: ReleaseVersion = ReleaseVersion {
    major: 0,
    minor: 1,
    patch: 0,
};

/// Versão publicada; a ordem dos campos é a ordem de comparação.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ReleaseVersion {
    major: u64,
    minor: u64,
    patch: u64,
}

impl ReleaseVersion {
    /// Lê `X.Y.Z`, sem o `v` da tag.
    pub(crate) fn parse(text: &str) -> Result<Self> {
        let numbers: Option<Vec<u64>> = text.split('.').map(parse_number).collect();
        let numbers = numbers.unwrap_or_default();
        let [major, minor, patch] = numbers[..] else {
            bail!("versão {text:?} fora do formato X.Y.Z");
        };
        Ok(Self {
            major,
            minor,
            patch,
        })
    }

    /// Lê uma tag `vX.Y.Z`; `None` para tag fora do formato.
    pub(crate) fn from_tag(tag: &str) -> Option<Self> {
        Self::parse(tag.strip_prefix('v')?).ok()
    }

    pub(crate) fn tag(self) -> String {
        format!("v{self}")
    }

    fn bumped(self, bump: Bump) -> Self {
        let Self {
            major,
            minor,
            patch,
        } = self;
        let (major, minor, patch) = match bump {
            // Em 0.x o breaking sobe o minor: a 1.0.0 é decisão, não consequência.
            Bump::Major if major > 0 => (major + 1, 0, 0),
            Bump::Major | Bump::Minor => (major, minor + 1, 0),
            Bump::Patch => (major, minor, patch + 1),
        };
        Self {
            major,
            minor,
            patch,
        }
    }
}

impl fmt::Display for ReleaseVersion {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Quanto um commit sobe a versão; a ordem das variantes é a do peso.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Bump {
    Patch,
    Minor,
    Major,
}

fn bump_of(commit: &ReleaseCommit) -> Option<Bump> {
    if commit.breaking {
        return Some(Bump::Major);
    }
    match commit.kind {
        CommitKind::Feat => Some(Bump::Minor),
        CommitKind::Fix | CommitKind::Perf => Some(Bump::Patch),
        CommitKind::Other => None,
    }
}

/// Recusa sinal e zero à esquerda: a tag remontada tem de ser a mesma que foi lida.
fn parse_number(text: &str) -> Option<u64> {
    let number: u64 = text.parse().ok()?;
    (number.to_string() == text).then_some(number)
}

/// A maior versão entre as tags no formato `vX.Y.Z`.
pub(crate) fn last_release(tags: &[String]) -> Option<ReleaseVersion> {
    tags.iter()
        .filter_map(|tag| ReleaseVersion::from_tag(tag))
        .max()
}

/// A versão que os commits desde `last` pedem; `None` quando nenhum pede release.
pub(crate) fn next_release(
    last: Option<ReleaseVersion>,
    commits: &[ReleaseCommit],
) -> Option<ReleaseVersion> {
    let bump = commits.iter().filter_map(bump_of).max()?;
    Some(last.map_or(FIRST_VERSION, |version| version.bumped(bump)))
}

#[cfg(test)]
mod tests;
