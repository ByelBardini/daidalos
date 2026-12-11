use serde_json::Value;

use super::*;
use crate::release::scratch::ScratchDir;

const INSTALLER: &str = "Daidalos_0.2.0_x64-setup.exe";

fn manifest_of<'a>(installer: &'a Path, signature: &'a Path) -> ReleaseManifest<'a> {
    ReleaseManifest {
        version: ReleaseVersion::parse("0.2.0").unwrap(),
        notes: "## Correções\n\n- a",
        published: OffsetDateTime::from_unix_timestamp(1_796_904_000).unwrap(),
        repository: "https://github.com/ByelBardini/daidalos",
        installer,
        signature,
    }
}

#[test]
fn the_manifest_describes_the_nsis_installer_of_the_tag() {
    let scratch = ScratchDir::new("manifest-full");
    let installer = scratch.file(INSTALLER, "exe");
    let signature = scratch.file("setup.exe.sig", "assinatura-em-base64\r\n");
    let written = manifest_of(&installer, &signature).write().unwrap();
    assert_eq!(written, installer.with_file_name("latest.json"));
    let json: Value = serde_json::from_str(&fs::read_to_string(written).unwrap()).unwrap();
    assert_eq!(
        json,
        json!({
            "version": "0.2.0",
            "notes": "## Correções\n\n- a",
            "pub_date": "2026-12-10T12:00:00Z",
            "platforms": { "windows-x86_64": {
                "url": "https://github.com/ByelBardini/daidalos/releases/download/v0.2.0/Daidalos_0.2.0_x64-setup.exe",
                "signature": "assinatura-em-base64",
                "format": "nsis",
            }},
        })
    );
}

fn refusal(installer: &Path, signature: &Path) -> String {
    let error = manifest_of(installer, signature).write().unwrap_err();
    format!("{error:#}")
}

#[test]
fn a_missing_signature_file_is_refused_naming_the_path() {
    let scratch = ScratchDir::new("manifest-no-sig");
    let installer = scratch.file(INSTALLER, "exe");
    let signature = installer.with_file_name("ausente.sig");
    let error = refusal(&installer, &signature);
    assert!(error.contains(&signature.display().to_string()), "{error}");
}

#[test]
fn an_empty_signature_file_is_refused_naming_the_path() {
    let scratch = ScratchDir::new("manifest-empty-sig");
    let installer = scratch.file(INSTALLER, "exe");
    let signature = scratch.file("vazio.sig", " \n");
    let error = refusal(&installer, &signature);
    assert!(error.contains(&signature.display().to_string()), "{error}");
    assert!(error.contains("vazio"), "{error}");
}

#[test]
fn a_missing_installer_is_refused_naming_the_path() {
    let scratch = ScratchDir::new("manifest-no-exe");
    let signature = scratch.file("setup.exe.sig", "x");
    let installer = signature.with_file_name(INSTALLER);
    let error = refusal(&installer, &signature);
    assert!(error.contains(&installer.display().to_string()), "{error}");
}

#[test]
fn an_installer_name_that_github_would_rename_is_refused() {
    let scratch = ScratchDir::new("manifest-spaced");
    let installer = scratch.file("Daidalos setup.exe", "exe");
    let signature = scratch.file("setup.exe.sig", "x");
    let error = refusal(&installer, &signature);
    assert!(error.contains("\"Daidalos setup.exe\""), "{error}");
}
