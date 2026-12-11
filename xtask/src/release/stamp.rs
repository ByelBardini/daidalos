//! Carimba a versão da release no `[workspace.package]` do `Cargo.toml` da raiz.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, ensure};

use super::version::ReleaseVersion;

/// Troca só a versão de `[workspace.package]` no manifesto em `path`.
pub(crate) fn stamp_file(path: &Path, version: ReleaseVersion) -> Result<()> {
    let manifest =
        fs::read_to_string(path).with_context(|| format!("não li {}", path.display()))?;
    let stamped = stamp_manifest(&manifest, version)
        .with_context(|| format!("não carimbei {}", path.display()))?;
    fs::write(path, stamped).with_context(|| format!("não gravei {}", path.display()))
}

fn stamp_manifest(manifest: &str, version: ReleaseVersion) -> Result<String> {
    let mut in_workspace_package = false;
    let mut found = false;
    let mut stamped = String::with_capacity(manifest.len());
    for line in manifest.split_inclusive('\n') {
        let text = line.trim_end();
        if text.starts_with('[') {
            in_workspace_package = text == "[workspace.package]";
        }
        if in_workspace_package && is_version_key(text) {
            found = true;
            // O resto da linha é o fim de linha original (CRLF no checkout do Windows).
            stamped += &version_line(version, &line[text.len()..]);
            continue;
        }
        stamped += line;
    }
    ensure!(found, "faltou `version = \"…\"` em [workspace.package]");
    Ok(stamped)
}

fn version_line(version: ReleaseVersion, ending: &str) -> String {
    format!("version = \"{version}\"{ending}")
}

fn is_version_key(line: &str) -> bool {
    line.split_once('=')
        .is_some_and(|(key, _)| key.trim() == "version")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::release::scratch::ScratchDir;

    fn manifest(workspace_version: &str) -> String {
        format!(
            "[package]\r\nversion = \"9.9.9\"\r\n\r\n[workspace.package]\r\n\
             version = \"{workspace_version}\"\r\nrust-version = \"1.99\"\r\n\r\n\
             [workspace.dependencies]\r\ndioxus = {{ version = \"0.7.9\" }}\r\n"
        )
    }

    fn version() -> ReleaseVersion {
        ReleaseVersion::parse("0.4.2").unwrap()
    }

    #[test]
    fn stamping_changes_only_the_workspace_package_version() {
        let stamped = stamp_manifest(&manifest("0.1.0"), version()).unwrap();
        assert_eq!(stamped, manifest("0.4.2"));
    }

    #[test]
    fn a_manifest_without_a_workspace_version_is_refused() {
        let error = stamp_manifest("[package]\nversion = \"1.0.0\"\n", version()).unwrap_err();
        assert!(error.to_string().contains("[workspace.package]"), "{error}");
    }

    #[test]
    fn stamping_a_file_rewrites_it_in_place() {
        let scratch = ScratchDir::new("stamp");
        let path = scratch.file("Cargo.toml", &manifest("0.1.0"));
        stamp_file(&path, version()).unwrap();
        assert_eq!(fs::read_to_string(path).unwrap(), manifest("0.4.2"));
    }
}
