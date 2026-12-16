//! A pasta escolhida para virar kit: nome, caminhos relativos e leitura.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// A pasta ou um arquivo dela não pôde ser lido.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::KitFolderError;
///
/// let error = KitFolderError {
///     path: "Gelo/trono.png".to_owned(),
///     reason: "access denied".to_owned(),
/// };
/// assert!(error.to_string().contains("Gelo/trono.png"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("kit folder entry {path} must be readable, failed: {reason}")]
pub struct KitFolderError {
    /// Caminho que falhou.
    pub path: String,
    /// Motivo devolvido pelo sistema.
    pub reason: String,
}

/// Porta da pasta de um kit.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{InMemoryKitFolder, KitFolder};
///
/// let folder: Box<dyn KitFolder> = Box::new(InMemoryKitFolder::new("Gelo"));
/// assert_eq!(folder.name(), "Gelo");
/// ```
pub trait KitFolder: Send + Sync {
    /// Nome da pasta, sem o caminho até ela. Vazio na raiz de um disco.
    fn name(&self) -> String;

    /// Todos os arquivos dentro dela, em qualquer profundidade, relativos a
    /// ela, com `/` e com a caixa do disco. Link simbólico e junção ficam fora.
    ///
    /// # Errors
    ///
    /// [`KitFolderError`] quando a pasta ou uma subpasta não pode ser listada.
    fn paths(&self) -> Result<Vec<String>, KitFolderError>;

    /// Os bytes de um dos caminhos de [`KitFolder::paths`].
    ///
    /// # Errors
    ///
    /// [`KitFolderError`] quando o arquivo não pode ser lido.
    fn read(&self, path: &str) -> Result<Vec<u8>, KitFolderError>;
}

/// Pasta do disco.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{KitFolder, LocalKitFolder};
///
/// let folder = LocalKitFolder::at(std::env::temp_dir().join("Masmorra"));
/// assert_eq!(folder.name(), "Masmorra");
/// ```
#[derive(Debug, Clone)]
pub struct LocalKitFolder {
    root: PathBuf,
}

impl LocalKitFolder {
    /// A pasta em `root`; nada é lido até pedir.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::{KitFolder, LocalKitFolder};
    ///
    /// let missing = LocalKitFolder::at(std::env::temp_dir().join("daidalos-nao-existe"));
    /// assert!(missing.paths().is_err());
    /// ```
    #[must_use]
    pub fn at(root: PathBuf) -> Self {
        Self { root }
    }
}

impl KitFolder for LocalKitFolder {
    fn name(&self) -> String {
        let name = self.root.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    }

    fn paths(&self) -> Result<Vec<String>, KitFolderError> {
        let mut found = Vec::new();
        let mut pending = vec![String::new()];
        while let Some(folder) = pending.pop() {
            list_into(&self.root, &folder, (&mut found, &mut pending))?;
        }
        found.sort();
        Ok(found)
    }

    fn read(&self, path: &str) -> Result<Vec<u8>, KitFolderError> {
        let file = self.root.join(path);
        std::fs::read(&file).map_err(|error| io_error(&file, &error))
    }
}

/// Separa o que há em `root/folder` em arquivos e subpastas por listar. O tipo
/// vem da entrada, sem seguir link: no Windows a junção também é `is_symlink`,
/// e nenhum dos dois é arquivo nem pasta aqui.
fn list_into(
    root: &Path,
    folder: &str,
    (files, folders): (&mut Vec<String>, &mut Vec<String>),
) -> Result<(), KitFolderError> {
    let absolute = root.join(folder);
    let failed = |error: std::io::Error| io_error(&absolute, &error);
    for entry in std::fs::read_dir(&absolute).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        let kind = entry.file_type().map_err(failed)?;
        let relative = joined(folder, &entry.file_name().to_string_lossy());
        if kind.is_dir() {
            folders.push(relative);
        } else if kind.is_file() {
            files.push(relative);
        }
    }
    Ok(())
}

fn joined(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        return name.to_owned();
    }
    format!("{folder}/{name}")
}

fn io_error(path: &Path, error: &std::io::Error) -> KitFolderError {
    folder_error(&path.display().to_string(), &error.to_string())
}

/// Fake de teste: os arquivos na memória, com falhas roteirizadas e a contagem
/// de leituras.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{InMemoryKitFolder, KitFolder};
///
/// let folder = InMemoryKitFolder::new("Gelo")
///     .with_file("trono.png", vec![1])
///     .with_unreadable("pilar.png", "access denied");
/// assert_eq!(folder.read("trono.png")?, [1]);
/// assert!(folder.read("pilar.png").is_err());
/// assert_eq!(folder.reads(), 2);
/// # Ok::<(), daidalos_app::services::KitFolderError>(())
/// ```
#[derive(Debug, Default)]
pub struct InMemoryKitFolder {
    name: String,
    files: BTreeMap<String, Result<Vec<u8>, String>>,
    listing_failure: Option<String>,
    reads: AtomicUsize,
}

impl InMemoryKitFolder {
    /// Pasta vazia com esse nome.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::{InMemoryKitFolder, KitFolder};
    ///
    /// assert!(InMemoryKitFolder::new("Gelo").paths()?.is_empty());
    /// # Ok::<(), daidalos_app::services::KitFolderError>(())
    /// ```
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            ..Self::default()
        }
    }

    /// Acrescenta um arquivo legível.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::{InMemoryKitFolder, KitFolder};
    ///
    /// let folder = InMemoryKitFolder::new("Gelo").with_file("a.png", vec![]);
    /// assert_eq!(folder.paths()?, ["a.png"]);
    /// # Ok::<(), daidalos_app::services::KitFolderError>(())
    /// ```
    #[must_use]
    pub fn with_file(mut self, path: &str, bytes: Vec<u8>) -> Self {
        self.files.insert(path.to_owned(), Ok(bytes));
        self
    }

    /// Acrescenta um arquivo que aparece na lista e falha ao ler.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::{InMemoryKitFolder, KitFolder};
    ///
    /// let folder = InMemoryKitFolder::new("Gelo").with_unreadable("a.png", "locked");
    /// assert!(folder.read("a.png").is_err());
    /// ```
    #[must_use]
    pub fn with_unreadable(mut self, path: &str, reason: &str) -> Self {
        self.files.insert(path.to_owned(), Err(reason.to_owned()));
        self
    }

    /// Faz a listagem da pasta falhar.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::{InMemoryKitFolder, KitFolder};
    ///
    /// assert!(InMemoryKitFolder::new("Gelo").unlistable("gone").paths().is_err());
    /// ```
    #[must_use]
    pub fn unlistable(mut self, reason: &str) -> Self {
        self.listing_failure = Some(reason.to_owned());
        self
    }

    /// Quantas vezes [`KitFolder::read`] foi chamado.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::InMemoryKitFolder;
    ///
    /// assert_eq!(InMemoryKitFolder::new("Gelo").reads(), 0);
    /// ```
    #[must_use]
    pub fn reads(&self) -> usize {
        self.reads.load(Ordering::Relaxed)
    }
}

impl KitFolder for InMemoryKitFolder {
    fn name(&self) -> String {
        self.name.clone()
    }

    fn paths(&self) -> Result<Vec<String>, KitFolderError> {
        if let Some(reason) = &self.listing_failure {
            return Err(folder_error(&self.name, reason));
        }
        Ok(self.files.keys().cloned().collect())
    }

    fn read(&self, path: &str) -> Result<Vec<u8>, KitFolderError> {
        self.reads.fetch_add(1, Ordering::Relaxed);
        match self.files.get(path) {
            Some(Ok(bytes)) => Ok(bytes.clone()),
            Some(Err(reason)) => Err(folder_error(path, reason)),
            None => Err(folder_error(path, "no such file")),
        }
    }
}

fn folder_error(path: &str, reason: &str) -> KitFolderError {
    KitFolderError {
        path: path.to_owned(),
        reason: reason.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pasta própria de cada teste, apagada no fim.
    struct KitTempFolder(PathBuf);

    impl KitTempFolder {
        fn new(test: &str) -> Self {
            let name = format!("daidalos-kit-folder-{}-{test}", std::process::id());
            let path = std::env::temp_dir().join(name);
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("temp dir is writable in tests");
            Self(path)
        }

        fn file(&self, relative: &str, bytes: &[u8]) -> &Self {
            let path = self.0.join(relative);
            let parent = path.parent().expect("file has a parent");
            std::fs::create_dir_all(parent).expect("temp dir is writable in tests");
            std::fs::write(path, bytes).expect("temp dir is writable in tests");
            self
        }

        fn folder(&self, relative: &str) -> LocalKitFolder {
            LocalKitFolder::at(self.0.join(relative))
        }
    }

    impl Drop for KitTempFolder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[cfg(windows)]
    fn link_folder(target: &Path, link: &Path) {
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .args([link, target])
            .stdout(std::process::Stdio::null())
            .status()
            .expect("cmd runs on windows");
        assert!(status.success(), "junction {link:?} must be created");
    }

    #[cfg(unix)]
    fn link_folder(target: &Path, link: &Path) {
        std::os::unix::fs::symlink(target, link).expect("symlink is allowed in temp");
    }

    #[test]
    fn name_is_the_last_component_of_the_path() {
        let temp = KitTempFolder::new("name");
        temp.file("Masmorra gelada/a.png", &[]);
        assert_eq!(temp.folder("Masmorra gelada").name(), "Masmorra gelada");
    }

    #[test]
    fn paths_are_recursive_relative_with_slashes_and_disk_case() {
        let temp = KitTempFolder::new("recursive");
        temp.file("kit/Trono.PNG", &[])
            .file("kit/Moveis/Salao/mesa.png", &[])
            .file("kit/kit.json", &[])
            .file("fora.png", &[]);
        let paths = temp.folder("kit").paths().expect("readable folder");
        assert_eq!(paths, ["Moveis/Salao/mesa.png", "Trono.PNG", "kit.json"]);
    }

    #[test]
    fn linked_folder_is_not_followed() {
        let temp = KitTempFolder::new("link");
        temp.file("kit/a.png", &[]).file("outside/b.png", &[]);
        link_folder(&temp.0.join("outside"), &temp.0.join("kit").join("atalho"));
        let paths = temp.folder("kit").paths().expect("readable folder");
        assert_eq!(paths, ["a.png"]);
    }

    #[cfg(unix)]
    #[test]
    fn linked_file_is_not_listed() {
        let temp = KitTempFolder::new("file-link");
        temp.file("kit/a.png", &[]).file("outside.png", &[]);
        link_folder(&temp.0.join("outside.png"), &temp.0.join("kit/b.png"));
        let paths = temp.folder("kit").paths().expect("readable folder");
        assert_eq!(paths, ["a.png"]);
    }

    #[test]
    fn read_returns_the_bytes_of_a_nested_file() {
        let temp = KitTempFolder::new("read");
        temp.file("kit/moveis/mesa.png", &[7, 8, 9]);
        let bytes = temp.folder("kit").read("moveis/mesa.png");
        assert_eq!(bytes, Ok(vec![7, 8, 9]));
    }

    #[test]
    fn read_of_a_missing_file_cites_the_path() {
        let temp = KitTempFolder::new("missing");
        let error = temp.folder("").read("sumiu.png").expect_err("no file");
        assert!(error.path.contains("sumiu.png"), "{error}");
    }

    #[test]
    fn listing_a_missing_folder_cites_the_path() {
        let temp = KitTempFolder::new("gone");
        let error = temp.folder("nada").paths().expect_err("no folder");
        assert!(error.path.contains("nada"), "{error}");
    }
}
