//! O crate temporário em `target/xtask-mockup/`: inclui as telas por
//! `#[path]`, depende do `daidalos-app` pelo caminho do workspace e grava o
//! HTML de cada tela renderizada por `dioxus-ssr`.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, ensure};

use super::{ScreenFolder, ScreenName};

const SCRATCH_DIR: &str = "target/xtask-mockup";

/// Uma tela já renderizada: o nome da rota e o HTML do componente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RenderedScreen {
    pub(crate) name: ScreenName,
    pub(crate) html: String,
}

/// Monta o crate temporário, roda e lê o HTML de cada tela.
pub(crate) fn render_screens(
    workspace: &Path,
    folder: &ScreenFolder,
) -> Result<Vec<RenderedScreen>> {
    let scratch = workspace.join(SCRATCH_DIR);
    let crate_dir = scratch.join("crate");
    let screens_dir = scratch.join("screens");
    write_crate(workspace, folder, &crate_dir)?;
    reset_dir(&screens_dir)?;
    run_crate(&crate_dir, &scratch.join("target"), &screens_dir)?;
    folder
        .screens
        .iter()
        .map(|(name, _)| read_rendered(&screens_dir, name))
        .collect()
}

fn write_crate(workspace: &Path, folder: &ScreenFolder, crate_dir: &Path) -> Result<()> {
    let root_manifest = read(&workspace.join("Cargo.toml"))?;
    fs::create_dir_all(crate_dir.join("src"))?;
    let manifest = cargo_manifest(workspace, &root_manifest)?;
    fs::write(crate_dir.join("Cargo.toml"), manifest)?;
    fs::write(crate_dir.join("src/main.rs"), main_source(folder))?;
    // O mesmo lock do workspace: o crate temporário compila as mesmas versões.
    fs::copy(workspace.join("Cargo.lock"), crate_dir.join("Cargo.lock"))
        .context("não copiei o Cargo.lock do workspace")?;
    Ok(())
}

fn reset_dir(dir: &Path) -> Result<()> {
    if dir.exists() {
        fs::remove_dir_all(dir).with_context(|| format!("não limpei {}", dir.display()))?;
    }
    fs::create_dir_all(dir).with_context(|| format!("não criei {}", dir.display()))
}

fn run_crate(crate_dir: &Path, target_dir: &Path, screens_dir: &Path) -> Result<()> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let status = Command::new(cargo)
        .arg("run")
        .arg("--quiet")
        .arg("--manifest-path")
        .arg(crate_dir.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(target_dir)
        .arg("--")
        .arg(screens_dir)
        // O stdout do xtask termina no caminho do index.html; o resto vai ao stderr.
        .stdout(std::io::stderr())
        .status()
        .context("não consegui rodar o cargo no crate das telas")?;
    ensure!(
        status.success(),
        "o crate das telas em {} falhou ({status}): veja o erro do compilador acima",
        crate_dir.display()
    );
    Ok(())
}

fn read_rendered(screens_dir: &Path, name: &ScreenName) -> Result<RenderedScreen> {
    let html = read(&screens_dir.join(format!("{}.html", name.as_str())))?;
    Ok(RenderedScreen {
        name: name.clone(),
        html,
    })
}

fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).with_context(|| format!("não li {}", path.display()))
}

/// O `Cargo.toml` do crate temporário, com as versões do `[workspace.dependencies]`.
pub(crate) fn cargo_manifest(workspace: &Path, root_manifest: &str) -> Result<String> {
    let dioxus = dependency_version(root_manifest, "dioxus")?;
    let dioxus_ssr = dependency_version(root_manifest, "dioxus-ssr")?;
    let app = toml_path(&workspace.join("app"));
    let core = toml_path(&workspace.join("crates/core"));
    Ok(format!(
        "[package]\nname = \"daidalos-mockup\"\nversion = \"0.0.0\"\nedition = \"2024\"\npublish = false\n\n\
         # Fora do workspace do Daidalos: o crate mora em target/.\n[workspace]\n\n\
         [dependencies]\ndaidalos-app = {{ path = {app} }}\ndaidalos-core = {{ path = {core} }}\n\
         dioxus = \"{dioxus}\"\ndioxus-ssr = \"{dioxus_ssr}\"\n"
    ))
}

/// A versão de `name` numa linha `name = "x"` ou `name = { version = "x", … }`.
fn dependency_version(manifest: &str, name: &str) -> Result<String> {
    let value = manifest
        .lines()
        .filter_map(|line| line.strip_prefix(name))
        .find_map(|rest| rest.trim_start().strip_prefix('='))
        .with_context(|| {
            format!("o Cargo.toml da raiz não declara {name:?} em [workspace.dependencies]")
        })?;
    let after_key = value.split_once("version").map_or(value, |(_, tail)| tail);
    let version = after_key.split('"').nth(1);
    version.map(str::to_owned).with_context(|| {
        format!("versão de {name:?} sem aspas: esperado `\"x.y\"`, veio {value:?}")
    })
}

fn toml_path(path: &Path) -> String {
    format!("{:?}", forward_slashes(path))
}

fn forward_slashes(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

/// O `main.rs` do crate temporário: um `mod` por arquivo da pasta e uma
/// chamada a `Tela()` por tela, gravando `<pasta>/<nome>.html`.
pub(crate) fn main_source(folder: &ScreenFolder) -> String {
    let mut source = String::from(
        "// Gerado pelo `cargo xtask mockup`; não edite.\n#![allow(non_snake_case, dead_code, unused_imports)]\n\n",
    );
    for module in folder.modules() {
        let path = forward_slashes(&module.path);
        let _ = writeln!(source, "#[path = {path:?}]\nmod {};", module.module);
    }
    source.push_str("\nconst SCREENS: &[(&str, fn() -> dioxus::prelude::Element)] = &[\n");
    for (name, _) in &folder.screens {
        let _ = writeln!(
            source,
            "    ({:?}, {}::Tela),",
            name.as_str(),
            name.module_ident()
        );
    }
    source.push_str(MAIN_FN);
    source
}

const MAIN_FN: &str = r#"];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out_dir = std::env::args().nth(1).ok_or("faltou a pasta de saída das telas")?;
    for (name, screen) in SCREENS {
        let mut dom = dioxus::prelude::VirtualDom::new(*screen);
        dom.provide_root_context(daidalos_app::i18n::Translator::pt_br()?);
        dom.rebuild_in_place();
        let path = std::path::Path::new(&out_dir).join(format!("{name}.html"));
        std::fs::write(path, dioxus_ssr::render(&dom))?;
    }
    Ok(())
}
"#;

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::mockup::ScreenSource;

    const ROOT_MANIFEST: &str = "[workspace.dependencies]\n\
        dioxus = { version = \"0.7.9\", features = [\"desktop\"] }\n\
        dioxus-ssr = \"0.7.9\"\n";

    fn folder() -> ScreenFolder {
        ScreenFolder {
            screens: vec![
                (
                    ScreenName::parse("moldura").unwrap(),
                    PathBuf::from("C:\\telas\\moldura.mockup.rs"),
                ),
                (
                    ScreenName::parse("moldura-vazio").unwrap(),
                    PathBuf::from("/telas/moldura-vazio.mockup.rs"),
                ),
            ],
            support: vec![ScreenSource {
                module: String::from("apoio"),
                path: PathBuf::from("/telas/apoio.rs"),
            }],
        }
    }

    #[test]
    fn manifest_depends_on_the_app_by_absolute_workspace_path() {
        let manifest = cargo_manifest(Path::new("C:\\repo"), ROOT_MANIFEST).unwrap();
        assert!(
            manifest.contains("daidalos-app = { path = \"C:/repo/app\" }"),
            "{manifest}"
        );
        assert!(manifest.contains("dioxus-ssr = \"0.7.9\""), "{manifest}");
        assert!(manifest.contains("dioxus = \"0.7.9\""), "{manifest}");
        assert!(manifest.contains("[workspace]\n"), "{manifest}");
    }

    #[test]
    fn manifest_without_dioxus_cites_the_missing_name() {
        let message = cargo_manifest(Path::new("/repo"), "[workspace.dependencies]\n")
            .unwrap_err()
            .to_string();
        assert!(message.contains("\"dioxus\""), "{message}");
    }

    #[test]
    fn main_source_has_one_mod_per_file() {
        let source = main_source(&folder());
        assert!(
            source.contains("#[path = \"C:/telas/moldura.mockup.rs\"]\nmod moldura;"),
            "{source}"
        );
        assert!(source.contains("mod moldura_vazio;"), "{source}");
        assert!(
            source.contains("#[path = \"/telas/apoio.rs\"]\nmod apoio;"),
            "{source}"
        );
    }

    #[test]
    fn main_source_calls_every_screen_once() {
        let source = main_source(&folder());
        assert!(source.contains("(\"moldura\", moldura::Tela),"), "{source}");
        assert!(
            source.contains("(\"moldura-vazio\", moldura_vazio::Tela),"),
            "{source}"
        );
        assert!(!source.contains("apoio::Tela"), "{source}");
    }
}
