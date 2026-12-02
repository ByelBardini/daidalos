//! `cargo xtask mockup <pasta das telas> [saída]`: renderiza cada
//! `*.mockup.rs` com os componentes reais do `daidalos-app` e grava um
//! `index.html` autocontido com uma rota `#<nome>` por tela.

mod page;
mod scaffold;

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};

const SCREEN_SUFFIX: &str = ".mockup.rs";
const DEFAULT_OUTPUT: &str = "target/mockup";

/// Nome de uma tela: vira a rota `#<nome>` e o módulo do crate temporário.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ScreenName(String);

impl ScreenName {
    fn parse(raw: &str) -> Result<Self> {
        let well_formed = !raw.is_empty()
            && !raw.starts_with('-')
            && raw
                .bytes()
                .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-'));
        ensure!(
            well_formed,
            "nome de tela {raw:?} inválido: esperado [a-z0-9-] começando por letra ou dígito"
        );
        Ok(Self(raw.to_owned()))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    /// O nome como identificador Rust (`moldura-vazio` → `moldura_vazio`).
    pub(crate) fn module_ident(&self) -> String {
        self.0.replace('-', "_")
    }
}

/// Um `.rs` da pasta das telas: tela (`<nome>.mockup.rs`) ou apoio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ScreenSource {
    pub(crate) module: String,
    pub(crate) path: PathBuf,
}

/// O que a pasta das telas tem: as telas em ordem de nome e os arquivos de apoio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ScreenFolder {
    pub(crate) screens: Vec<(ScreenName, PathBuf)>,
    pub(crate) support: Vec<ScreenSource>,
}

impl ScreenFolder {
    /// Todos os módulos do crate temporário: telas e apoio.
    pub(crate) fn modules(&self) -> Vec<ScreenSource> {
        let screens = self.screens.iter().map(|(name, path)| ScreenSource {
            module: name.module_ident(),
            path: path.clone(),
        });
        screens.chain(self.support.iter().cloned()).collect()
    }
}

/// Roda a tarefa com os argumentos depois de `mockup` e devolve o `index.html`.
pub(crate) fn run(args: &[String]) -> Result<PathBuf> {
    let [screens_arg, rest @ ..] = args else {
        bail!("faltou a pasta das telas: esperado `cargo xtask mockup <pasta das telas> [saída]`");
    };
    let output_arg = rest.first().map_or(DEFAULT_OUTPUT, String::as_str);
    let workspace = workspace_root()?;
    let screens_dir = std::path::absolute(screens_arg)?;
    let output_dir = std::path::absolute(output_arg)?;
    let folder = discover(&screens_dir)?;
    let rendered = scaffold::render_screens(&workspace, &folder)?;
    page::write_index(&workspace, &rendered, &output_dir)
}

pub(crate) fn workspace_root() -> Result<PathBuf> {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = manifest_dir
        .parent()
        .with_context(|| format!("{} não tem pasta acima", manifest_dir.display()))?;
    Ok(root.to_path_buf())
}

/// Acha as telas (`*.mockup.rs`) e o apoio (outros `.rs`) da pasta.
pub(crate) fn discover(dir: &Path) -> Result<ScreenFolder> {
    let entries =
        fs::read_dir(dir).with_context(|| format!("não li a pasta das telas {}", dir.display()))?;
    let mut folder = ScreenFolder {
        screens: Vec::new(),
        support: Vec::new(),
    };
    for entry in entries {
        classify(&entry?.path(), &mut folder)?;
    }
    ensure!(
        !folder.screens.is_empty(),
        "a pasta {} não tem nenhum *{SCREEN_SUFFIX}",
        dir.display()
    );
    folder.screens.sort();
    folder
        .support
        .sort_by(|left, right| left.module.cmp(&right.module));
    Ok(folder)
}

fn classify(path: &Path, folder: &mut ScreenFolder) -> Result<()> {
    let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
        return Ok(());
    };
    if let Some(stem) = file_name.strip_suffix(SCREEN_SUFFIX) {
        folder
            .screens
            .push((ScreenName::parse(stem)?, path.to_path_buf()));
        return Ok(());
    }
    if let Some(stem) = file_name.strip_suffix(".rs") {
        let module = ScreenName::parse(stem)?.module_ident();
        folder.support.push(ScreenSource {
            module,
            path: path.to_path_buf(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct ScratchDir(PathBuf);

    impl ScratchDir {
        fn with_files(label: &str, files: &[&str]) -> Self {
            let dir =
                std::env::temp_dir().join(format!("xtask-mockup-{label}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            for file in files {
                fs::write(dir.join(file), "").unwrap();
            }
            Self(dir)
        }
    }

    impl Drop for ScratchDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn names(folder: &ScreenFolder) -> Vec<&str> {
        folder
            .screens
            .iter()
            .map(|(name, _)| name.as_str())
            .collect()
    }

    #[test]
    fn discover_lists_screens_by_name_and_keeps_support_files() {
        let dir = ScratchDir::with_files(
            "ok",
            &[
                "moldura-vazio.mockup.rs",
                "moldura.mockup.rs",
                "apoio.rs",
                "notas.md",
            ],
        );
        let folder = discover(&dir.0).unwrap();
        assert_eq!(names(&folder), ["moldura", "moldura-vazio"]);
        let support: Vec<&str> = folder
            .support
            .iter()
            .map(|source| source.module.as_str())
            .collect();
        assert_eq!(support, ["apoio"]);
    }

    #[test]
    fn discover_rejects_uppercase_screen_name() {
        let dir = ScratchDir::with_files("upper", &["Moldura.mockup.rs"]);
        let message = discover(&dir.0).unwrap_err().to_string();
        assert!(message.contains("\"Moldura\""), "{message}");
        assert!(message.contains("[a-z0-9-]"), "{message}");
    }

    #[test]
    fn discover_rejects_underscore_screen_name() {
        let dir = ScratchDir::with_files("underscore", &["moldura_vazia.mockup.rs"]);
        let message = discover(&dir.0).unwrap_err().to_string();
        assert!(message.contains("\"moldura_vazia\""), "{message}");
    }

    #[test]
    fn discover_without_screens_cites_the_folder() {
        let dir = ScratchDir::with_files("empty", &["apoio.rs"]);
        let message = discover(&dir.0).unwrap_err().to_string();
        assert!(message.contains(&dir.0.display().to_string()), "{message}");
        assert!(message.contains(SCREEN_SUFFIX), "{message}");
    }

    #[test]
    fn discover_on_missing_folder_cites_the_path() {
        let missing = std::env::temp_dir().join("xtask-mockup-nao-existe-7f3a");
        let message = format!("{:#}", discover(&missing).unwrap_err());
        assert!(
            message.contains(&missing.display().to_string()),
            "{message}"
        );
    }

    #[test]
    fn module_ident_turns_hyphens_into_underscores() {
        let name = ScreenName::parse("moldura-vazio").unwrap();
        assert_eq!(name.module_ident(), "moldura_vazio");
    }

    #[test]
    fn modules_lists_screens_then_support() {
        let dir = ScratchDir::with_files("modules", &["moldura.mockup.rs", "apoio.rs"]);
        let folder = discover(&dir.0).unwrap();
        let modules: Vec<String> = folder
            .modules()
            .into_iter()
            .map(|source| source.module)
            .collect();
        assert_eq!(modules, ["moldura", "apoio"]);
    }
}
