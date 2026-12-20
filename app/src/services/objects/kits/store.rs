//! Índice dos kits importados, em `<dados>/daidalos/objects/kits/index.json`. As
//! imagens não moram aqui: ficam por hash nos caches de objetos e de texturas,
//! então remover um kit não muda nenhum mapa.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use daidalos_core::document::{Color, ContentHash, LightSource, ObjectSize};
use daidalos_core::library::TagName;
use serde::{Deserialize, Serialize};

use crate::services::file_lock::FileLock;

const INDEX_FILE: &str = "index.json";

/// Um kit importado: o nome e o que ele põe no painel Objetos e na aba Textura.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{InMemoryKitStore, Kit, KitStore};
///
/// let store = InMemoryKitStore::default();
/// let kit = Kit { name: "Gelo".to_owned(), objects: vec![], textures: vec![] };
/// store.save(kit.clone())?;
/// assert_eq!(store.list()?, vec![kit]);
/// # Ok::<(), daidalos_app::services::KitStoreError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kit {
    /// Nome do kit, que também o identifica (sem caixa e sem espaços nas pontas).
    pub name: String,
    /// Os objetos, na ordem em que foram importados.
    pub objects: Vec<KitObject>,
    /// As texturas, na ordem em que foram importadas.
    pub textures: Vec<KitTexture>,
}

/// Um objeto de um kit.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::KitObject;
/// use daidalos_core::document::{ContentHash, ObjectSize};
///
/// let pillar = KitObject {
///     hash: ContentHash::from_hex(&"ab".repeat(32))?,
///     name: "Pilar".to_owned(),
///     group: None,
///     size: ObjectSize::new(1.0, 1.0)?,
///     light: None,
///     blocks_light: true,
///     tags: vec![],
/// };
/// assert!(pillar.blocks_light);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KitObject {
    /// Hash da imagem no cache de objetos, o que o documento grava.
    pub hash: ContentHash,
    /// Nome mostrado no painel.
    pub name: String,
    /// Subpastas do kit unidas por ` / `; `None` na raiz.
    pub group: Option<String>,
    /// Tamanho em células, na escala 1.
    pub size: ObjectSize,
    /// A luz com que o objeto nasce.
    pub light: Option<LightSource>,
    /// Se o objeto nasce fazendo sombra.
    pub blocks_light: bool,
    /// Tags que o `kit.json` declarou; índice gravado antes delas abre sem.
    #[serde(default)]
    pub tags: Vec<TagName>,
}

/// Uma textura de um kit.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::KitTexture;
/// use daidalos_core::document::{Color, ContentHash};
///
/// let ice = KitTexture {
///     hash: ContentHash::from_hex(&"ab".repeat(32))?,
///     name: "Gelo rachado".to_owned(),
///     group: None,
///     average: Color::from_hex("#a0c4ff")?,
/// };
/// assert_eq!(ice.average.to_hex(), "#a0c4ff");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KitTexture {
    /// Hash da imagem no cache de texturas, o que o documento grava.
    pub hash: ContentHash,
    /// Nome mostrado na aba Textura.
    pub name: String,
    /// Subpastas do kit unidas por ` / `, sem o `texturas` inicial; `None` na raiz.
    pub group: Option<String>,
    /// Cor média, para onde a imagem ainda não carregou.
    pub average: Color,
}

/// O índice dos kits recusou a operação.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::KitStoreError;
///
/// let error = KitStoreError::Storage {
///     path: "kits/index.json".to_owned(),
///     reason: "access denied".to_owned(),
/// };
/// assert!(error.to_string().contains("kits/index.json"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum KitStoreError {
    /// O índice existe mas não pôde ser lido como a lista de kits.
    #[error("kit index at {path} must be a JSON list of kits, failed: {reason}")]
    CorruptIndex {
        /// Caminho do índice.
        path: String,
        /// Motivo dado pelo leitor.
        reason: String,
    },
    /// A pasta ou o arquivo do índice não pôde ser usado.
    #[error("kit index at {path} must be readable and writable, failed: {reason}")]
    Storage {
        /// Caminho que falhou.
        path: String,
        /// Motivo devolvido pelo sistema.
        reason: String,
    },
}

/// Porta do índice dos kits. `Send + Sync`: a importação roda numa thread.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{InMemoryKitStore, KitStore};
///
/// let store: Box<dyn KitStore> = Box::new(InMemoryKitStore::default());
/// assert!(store.list()?.is_empty());
/// # Ok::<(), daidalos_app::services::KitStoreError>(())
/// ```
pub trait KitStore: Send + Sync {
    /// Os kits, em ordem alfabética sem diferenciar caixa.
    ///
    /// # Errors
    ///
    /// [`KitStoreError`] quando o índice não pode ser lido.
    fn list(&self) -> Result<Vec<Kit>, KitStoreError>;

    /// Grava o kit, com o nome aparado. Um kit de mesmo nome (sem caixa e sem
    /// espaços nas pontas) é substituído por inteiro.
    ///
    /// # Errors
    ///
    /// [`KitStoreError`] quando o índice não pode ser lido ou gravado; índice
    /// corrompido não é sobrescrito.
    fn save(&self, kit: Kit) -> Result<(), KitStoreError>;

    /// Tira o kit da lista, pelo nome. Nome que não existe é `Ok`; as imagens
    /// ficam no disco.
    ///
    /// # Errors
    ///
    /// [`KitStoreError`] quando o índice não pode ser lido ou gravado.
    fn remove(&self, name: &str) -> Result<(), KitStoreError>;
}

/// Índice em arquivo: `<raiz>/index.json`.
///
/// # Examples
///
/// ```no_run
/// use daidalos_app::services::{KitStore, LocalKitStore};
///
/// let kits = LocalKitStore::in_data_dir()?.list()?;
/// # Ok::<(), daidalos_app::services::KitStoreError>(())
/// ```
#[derive(Debug)]
pub struct LocalKitStore {
    root: PathBuf,
}

/// Fake de teste: guarda na memória, com as mesmas regras de nome e de ordem.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{InMemoryKitStore, KitStore};
///
/// assert_eq!(InMemoryKitStore::default().remove("Gelo"), Ok(()));
/// ```
#[derive(Debug, Default)]
pub struct InMemoryKitStore {
    kits: Mutex<Vec<Kit>>,
}

impl LocalKitStore {
    /// Índice numa pasta qualquer (usado pelos testes).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::LocalKitStore;
    ///
    /// let store = LocalKitStore::at(std::env::temp_dir().join("daidalos-kits-exemplo"));
    /// ```
    #[must_use]
    pub fn at(root: PathBuf) -> Self {
        Self { root }
    }

    /// Índice na pasta de dados do usuário.
    ///
    /// # Errors
    ///
    /// [`KitStoreError::Storage`] quando o sistema não informa a pasta.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use daidalos_app::services::LocalKitStore;
    ///
    /// let store = LocalKitStore::in_data_dir()?;
    /// # Ok::<(), daidalos_app::services::KitStoreError>(())
    /// ```
    pub fn in_data_dir() -> Result<Self, KitStoreError> {
        let base = crate::services::data_base().ok_or_else(|| KitStoreError::Storage {
            path: "<data dir>".to_owned(),
            reason: "the operating system has no user data directory".to_owned(),
        })?;
        Ok(Self::at(
            base.join(crate::services::APP_FOLDER)
                .join("objects")
                .join("kits"),
        ))
    }

    fn index_path(&self) -> PathBuf {
        self.root.join(INDEX_FILE)
    }

    /// Vale entre processos: a janela e o `--mcp` gravam o mesmo índice.
    fn lock(&self) -> Result<FileLock, KitStoreError> {
        let path = self.index_path();
        FileLock::acquire(&path).map_err(|error| storage_error(&path, &error))
    }

    /// Grava ao lado e renomeia: uma queda no meio não deixa o índice pela metade.
    fn write_index(&self, kits: &[Kit]) -> Result<(), KitStoreError> {
        std::fs::create_dir_all(&self.root).map_err(|error| storage_error(&self.root, &error))?;
        let target = self.index_path();
        let draft = target.with_extension("json.tmp");
        let json =
            serde_json::to_vec_pretty(kits).map_err(|error| corrupt_index(&target, &error))?;
        std::fs::write(&draft, json).map_err(|error| storage_error(&draft, &error))?;
        std::fs::rename(&draft, &target).map_err(|error| storage_error(&target, &error))
    }
}

impl KitStore for LocalKitStore {
    fn list(&self) -> Result<Vec<Kit>, KitStoreError> {
        let path = self.index_path();
        match std::fs::read(&path) {
            Ok(json) => serde_json::from_slice(&json).map_err(|error| corrupt_index(&path, &error)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) => Err(storage_error(&path, &error)),
        }
    }

    fn save(&self, kit: Kit) -> Result<(), KitStoreError> {
        let _writing = self.lock()?;
        let mut kits = self.list()?;
        upsert(&mut kits, kit);
        self.write_index(&kits)
    }

    fn remove(&self, name: &str) -> Result<(), KitStoreError> {
        let _writing = self.lock()?;
        let mut kits = self.list()?;
        if !discard(&mut kits, name) {
            return Ok(());
        }
        self.write_index(&kits)
    }
}

impl KitStore for InMemoryKitStore {
    fn list(&self) -> Result<Vec<Kit>, KitStoreError> {
        Ok(locked(&self.kits).clone())
    }

    fn save(&self, kit: Kit) -> Result<(), KitStoreError> {
        upsert(&mut locked(&self.kits), kit);
        Ok(())
    }

    fn remove(&self, name: &str) -> Result<(), KitStoreError> {
        discard(&mut locked(&self.kits), name);
        Ok(())
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// O que identifica um kit: o nome sem caixa e sem espaços nas pontas.
fn name_key(name: &str) -> String {
    name.trim().to_lowercase()
}

fn upsert(kits: &mut Vec<Kit>, mut kit: Kit) {
    let trimmed = kit.name.trim().to_owned();
    kit.name = trimmed;
    discard(kits, &kit.name);
    kits.push(kit);
    kits.sort_by_cached_key(|kit| name_key(&kit.name));
}

/// Se havia um kit com o nome.
fn discard(kits: &mut Vec<Kit>, name: &str) -> bool {
    let before = kits.len();
    let key = name_key(name);
    kits.retain(|kit| name_key(&kit.name) != key);
    kits.len() != before
}

fn storage_error(path: &Path, error: &std::io::Error) -> KitStoreError {
    KitStoreError::Storage {
        path: path.display().to_string(),
        reason: error.to_string(),
    }
}

fn corrupt_index(path: &Path, error: &serde_json::Error) -> KitStoreError {
    KitStoreError::CorruptIndex {
        path: path.display().to_string(),
        reason: error.to_string(),
    }
}

#[cfg(test)]
mod tests;
