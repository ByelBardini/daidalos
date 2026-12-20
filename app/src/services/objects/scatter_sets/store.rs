//! Os conjuntos gravados em `<dados>/daidalos/objects/scatter-sets.json`.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::{ScatterSet, ScatterSetName};

use crate::services::file_lock::FileLock;

const SETS_FILE: &str = "scatter-sets.json";

/// O arquivo dos conjuntos recusou a operação.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::ScatterSetStoreError;
///
/// let error = ScatterSetStoreError::NameTaken { name: "Floresta".to_owned() };
/// assert!(error.to_string().contains("Floresta"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ScatterSetStoreError {
    /// O arquivo existe mas não pôde ser lido como a lista de conjuntos.
    #[error("scatter sets at {path} must be a JSON list of sets, failed: {reason}")]
    CorruptFile {
        /// Caminho do arquivo.
        path: String,
        /// Motivo dado pelo leitor.
        reason: String,
    },
    /// A pasta ou o arquivo não pôde ser usado.
    #[error("scatter sets at {path} must be readable and writable, failed: {reason}")]
    Storage {
        /// Caminho que falhou.
        path: String,
        /// Motivo devolvido pelo sistema.
        reason: String,
    },
    /// Outro conjunto já usa o nome, sem diferenciar caixa.
    #[error("scatter set name must be unused, got {name:?}")]
    NameTaken {
        /// O nome pedido.
        name: String,
    },
    /// Não há conjunto com o nome a renomear.
    #[error("scatter set to rename must exist, got {name:?}")]
    NotFound {
        /// O nome procurado.
        name: String,
    },
}

/// Porta dos conjuntos salvos. Os nomes se comparam sem caixa.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{InMemoryScatterSetStore, ScatterSetStore};
///
/// let store: Box<dyn ScatterSetStore> = Box::new(InMemoryScatterSetStore::default());
/// assert!(store.list()?.is_empty());
/// # Ok::<(), daidalos_app::services::ScatterSetStoreError>(())
/// ```
pub trait ScatterSetStore: Send + Sync {
    /// Os conjuntos, em ordem alfabética sem diferenciar caixa.
    ///
    /// # Errors
    ///
    /// [`ScatterSetStoreError`] quando o arquivo não pode ser lido.
    fn list(&self) -> Result<Vec<ScatterSet>, ScatterSetStoreError>;

    /// Grava o conjunto; o de mesmo nome é substituído por inteiro.
    ///
    /// # Errors
    ///
    /// [`ScatterSetStoreError`] quando o arquivo não pode ser lido ou gravado;
    /// arquivo corrompido não é sobrescrito.
    fn save(&self, set: ScatterSet) -> Result<(), ScatterSetStoreError>;

    /// Troca o nome de um conjunto; mudar só a caixa vale.
    ///
    /// # Errors
    ///
    /// [`ScatterSetStoreError::NameTaken`] quando outro conjunto usa `to`,
    /// [`ScatterSetStoreError::NotFound`] sem conjunto `from`, e as do arquivo.
    fn rename(&self, from: &ScatterSetName, to: ScatterSetName)
    -> Result<(), ScatterSetStoreError>;

    /// Apaga o conjunto; nome que não existe é `Ok`.
    ///
    /// # Errors
    ///
    /// [`ScatterSetStoreError`] quando o arquivo não pode ser lido ou gravado.
    fn remove(&self, name: &ScatterSetName) -> Result<(), ScatterSetStoreError>;
}

/// Conjuntos em arquivo: `<raiz>/scatter-sets.json`.
///
/// # Examples
///
/// ```no_run
/// use daidalos_app::services::{LocalScatterSetStore, ScatterSetStore};
///
/// let sets = LocalScatterSetStore::in_data_dir()?.list()?;
/// # Ok::<(), daidalos_app::services::ScatterSetStoreError>(())
/// ```
#[derive(Debug)]
pub struct LocalScatterSetStore {
    root: PathBuf,
}

/// Fake de teste: guarda na memória, com as mesmas regras de nome e de ordem.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{InMemoryScatterSetStore, ScatterSetName, ScatterSetStore};
///
/// let gone = ScatterSetName::new("Floresta")?;
/// assert!(InMemoryScatterSetStore::default().remove(&gone).is_ok());
/// # Ok::<(), daidalos_app::services::ScatterSetError>(())
/// ```
#[derive(Debug, Default)]
pub struct InMemoryScatterSetStore {
    sets: Mutex<Vec<ScatterSet>>,
}

impl LocalScatterSetStore {
    /// Arquivo numa pasta qualquer (usado pelos testes).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::LocalScatterSetStore;
    ///
    /// let store = LocalScatterSetStore::at(std::env::temp_dir().join("daidalos-conjuntos"));
    /// ```
    #[must_use]
    pub fn at(root: PathBuf) -> Self {
        Self { root }
    }

    /// Arquivo na pasta de dados do usuário.
    ///
    /// # Errors
    ///
    /// [`ScatterSetStoreError::Storage`] quando o sistema não informa a pasta.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use daidalos_app::services::LocalScatterSetStore;
    ///
    /// let store = LocalScatterSetStore::in_data_dir()?;
    /// # Ok::<(), daidalos_app::services::ScatterSetStoreError>(())
    /// ```
    pub fn in_data_dir() -> Result<Self, ScatterSetStoreError> {
        let base = crate::services::data_base().ok_or_else(|| ScatterSetStoreError::Storage {
            path: "<data dir>".to_owned(),
            reason: "the operating system has no user data directory".to_owned(),
        })?;
        Ok(Self::at(
            base.join(crate::services::APP_FOLDER).join("objects"),
        ))
    }

    fn file_path(&self) -> PathBuf {
        self.root.join(SETS_FILE)
    }

    /// Vale entre processos: a janela e o `--mcp` gravam o mesmo arquivo.
    fn lock(&self) -> Result<FileLock, ScatterSetStoreError> {
        let path = self.file_path();
        FileLock::acquire(&path).map_err(|error| storage_error(&path, &error))
    }

    /// Grava ao lado e renomeia: uma queda no meio não deixa o arquivo pela metade.
    fn write_file(&self, sets: &[ScatterSet]) -> Result<(), ScatterSetStoreError> {
        std::fs::create_dir_all(&self.root).map_err(|error| storage_error(&self.root, &error))?;
        let target = self.file_path();
        let draft = target.with_extension("json.tmp");
        let json =
            serde_json::to_vec_pretty(sets).map_err(|error| corrupt_file(&target, &error))?;
        std::fs::write(&draft, json).map_err(|error| storage_error(&draft, &error))?;
        std::fs::rename(&draft, &target).map_err(|error| storage_error(&target, &error))
    }
}

impl ScatterSetStore for LocalScatterSetStore {
    fn list(&self) -> Result<Vec<ScatterSet>, ScatterSetStoreError> {
        let path = self.file_path();
        match std::fs::read(&path) {
            Ok(json) => serde_json::from_slice(&json).map_err(|error| corrupt_file(&path, &error)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) => Err(storage_error(&path, &error)),
        }
    }

    fn save(&self, set: ScatterSet) -> Result<(), ScatterSetStoreError> {
        let _writing = self.lock()?;
        let mut sets = self.list()?;
        upsert(&mut sets, set);
        self.write_file(&sets)
    }

    fn rename(
        &self,
        from: &ScatterSetName,
        to: ScatterSetName,
    ) -> Result<(), ScatterSetStoreError> {
        let _writing = self.lock()?;
        let mut sets = self.list()?;
        retitle(&mut sets, from, to)?;
        self.write_file(&sets)
    }

    fn remove(&self, name: &ScatterSetName) -> Result<(), ScatterSetStoreError> {
        let _writing = self.lock()?;
        let mut sets = self.list()?;
        if !discard(&mut sets, name) {
            return Ok(());
        }
        self.write_file(&sets)
    }
}

impl ScatterSetStore for InMemoryScatterSetStore {
    fn list(&self) -> Result<Vec<ScatterSet>, ScatterSetStoreError> {
        Ok(locked(&self.sets).clone())
    }

    fn save(&self, set: ScatterSet) -> Result<(), ScatterSetStoreError> {
        upsert(&mut locked(&self.sets), set);
        Ok(())
    }

    fn rename(
        &self,
        from: &ScatterSetName,
        to: ScatterSetName,
    ) -> Result<(), ScatterSetStoreError> {
        retitle(&mut locked(&self.sets), from, to)
    }

    fn remove(&self, name: &ScatterSetName) -> Result<(), ScatterSetStoreError> {
        discard(&mut locked(&self.sets), name);
        Ok(())
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn position(sets: &[ScatterSet], name: &ScatterSetName) -> Option<usize> {
    let key = name.folded();
    sets.iter().position(|set| set.name().folded() == key)
}

fn upsert(sets: &mut Vec<ScatterSet>, set: ScatterSet) {
    discard(sets, set.name());
    sets.push(set);
    sort(sets);
}

/// Recusa antes de mexer na lista, para o erro não custar o conjunto.
fn retitle(
    sets: &mut Vec<ScatterSet>,
    from: &ScatterSetName,
    to: ScatterSetName,
) -> Result<(), ScatterSetStoreError> {
    let Some(at) = position(sets, from) else {
        let name = from.as_str().to_owned();
        return Err(ScatterSetStoreError::NotFound { name });
    };
    if position(sets, &to).is_some_and(|other| other != at) {
        let name = to.as_str().to_owned();
        return Err(ScatterSetStoreError::NameTaken { name });
    }
    let renamed = sets.remove(at).renamed(to);
    sets.push(renamed);
    sort(sets);
    Ok(())
}

fn sort(sets: &mut [ScatterSet]) {
    sets.sort_by_cached_key(|set| set.name().folded());
}

/// Se havia um conjunto com o nome.
fn discard(sets: &mut Vec<ScatterSet>, name: &ScatterSetName) -> bool {
    let found = position(sets, name);
    if let Some(at) = found {
        sets.remove(at);
    }
    found.is_some()
}

fn storage_error(path: &Path, error: &std::io::Error) -> ScatterSetStoreError {
    ScatterSetStoreError::Storage {
        path: path.display().to_string(),
        reason: error.to_string(),
    }
}

fn corrupt_file(path: &Path, error: &serde_json::Error) -> ScatterSetStoreError {
    ScatterSetStoreError::CorruptFile {
        path: path.display().to_string(),
        reason: error.to_string(),
    }
}
