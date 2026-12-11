//! O `latest.json` que o `cargo-packager-updater` do app lê.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use serde_json::json;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::version::ReleaseVersion;

/// O que o manifesto diz sobre uma release; a data vem de fora.
pub(crate) struct ReleaseManifest<'a> {
    pub(crate) version: ReleaseVersion,
    pub(crate) notes: &'a str,
    pub(crate) published: OffsetDateTime,
    pub(crate) repository: &'a str,
    pub(crate) installer: &'a Path,
    pub(crate) signature: &'a Path,
}

impl ReleaseManifest<'_> {
    /// Grava o `latest.json` ao lado do instalador e devolve o caminho.
    pub(crate) fn write(&self) -> Result<PathBuf> {
        let manifest = serde_json::to_string_pretty(&self.to_json()?)
            .context("o manifesto só tem texto: sempre serializa")?;
        let path = self.installer.with_file_name("latest.json");
        fs::write(&path, manifest).with_context(|| format!("não gravei {}", path.display()))?;
        Ok(path)
    }

    fn to_json(&self) -> Result<serde_json::Value> {
        let Self {
            version,
            repository,
            ..
        } = self;
        let asset = self.asset_name()?;
        let tag = version.tag();
        Ok(json!({
            "version": version.to_string(),
            "notes": self.notes,
            "pub_date": self.published.format(&Rfc3339)?,
            "platforms": { "windows-x86_64": {
                "url": format!("{repository}/releases/download/{tag}/{asset}"),
                "signature": self.read_signature()?,
                "format": "nsis",
            }},
        }))
    }

    /// O nome do instalador, que é o nome do asset na release.
    fn asset_name(&self) -> Result<&str> {
        let installer = self.installer;
        ensure!(
            installer.is_file(),
            "instalador {} não existe",
            installer.display()
        );
        let name = installer
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        ensure!(
            name.bytes().all(is_asset_byte),
            "nome de instalador {name:?} o GitHub renomearia: esperado só [A-Za-z0-9._-]"
        );
        Ok(name)
    }

    fn read_signature(&self) -> Result<String> {
        let path = self.signature.display();
        let content = fs::read_to_string(self.signature)
            .with_context(|| format!("não li a assinatura {path}"))?;
        let signature = content.trim();
        ensure!(
            !signature.is_empty(),
            "arquivo de assinatura {path} está vazio"
        );
        Ok(String::from(signature))
    }
}

fn is_asset_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')
}

#[cfg(test)]
mod tests;
