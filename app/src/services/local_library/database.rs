//! O arquivo do banco: abrir (WAL, chaves estrangeiras, espera do lock), recusar
//! o banco de um app mais novo, copiar antes de migrar e aplicar as migrações.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use sqlx::migrate::{MigrateError, Migrator};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::{ConnectOptions, Connection, Sqlite, SqliteConnection, SqlitePool, Transaction};

static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// Onde o banco mora dentro da base da pasta de dados ([`crate::services::data_base`]).
///
/// # Examples
///
/// ```
/// use std::path::Path;
/// use daidalos_app::services::library_path;
///
/// let path = library_path(Path::new("perfil"));
/// assert_eq!(path, Path::new("perfil").join(".daidalos").join("library.db"));
/// ```
#[must_use]
pub fn library_path(data_dir: &Path) -> PathBuf {
    data_dir
        .join(crate::services::APP_FOLDER)
        .join("library.db")
}

/// Por que o banco local não abriu, sempre citando o arquivo.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::LocalDatabaseError;
///
/// let error = LocalDatabaseError::NewerThanApp {
///     path: "library.db".into(),
///     found: 3,
///     latest: 1,
/// };
/// assert!(error.to_string().contains("library.db"));
/// ```
#[derive(Debug, thiserror::Error)]
pub enum LocalDatabaseError {
    /// O sistema não informou a pasta de dados do usuário.
    #[error("cannot locate library.db: expected a user data directory, got none")]
    NoDataDir,
    /// A pasta do banco não pôde ser criada.
    #[error("cannot create the folder of {path}: {source}")]
    Directory {
        /// O arquivo do banco.
        path: PathBuf,
        /// A falha do sistema de arquivos.
        source: io::Error,
    },
    /// O banco tem uma migração que este app não conhece; nada foi escrito.
    #[error("{path} needs migrations up to <= {latest}, got {found}: update Daidalos")]
    NewerThanApp {
        /// O arquivo do banco.
        path: PathBuf,
        /// A migração desconhecida mais nova gravada nele.
        found: i64,
        /// A última migração deste app.
        latest: i64,
    },
    /// O arquivo não abriu como banco SQLite.
    #[error("cannot open {path} as a library database: {source}")]
    Open {
        /// O arquivo do banco.
        path: PathBuf,
        /// A falha do SQLite.
        source: sqlx::Error,
    },
    /// A cópia `library.db.bak` falhou; a migração não rodou.
    #[error("cannot back up {path} before migrating: {source}")]
    Backup {
        /// O arquivo do banco.
        path: PathBuf,
        /// A falha da cópia.
        source: sqlx::Error,
    },
    /// Uma migração falhou ou mudou depois de aplicada.
    #[error("cannot migrate {path}: {source}")]
    Migrate {
        /// O arquivo do banco.
        path: PathBuf,
        /// A falha do migrador.
        source: MigrateError,
    },
}

/// O banco da biblioteca, já migrado. Uma conexão só: o app tem um usuário, e
/// assim ler e gravar na mesma transação não disputa lock consigo mesmo.
///
/// # Examples
///
/// ```no_run
/// # async fn open() -> Result<(), daidalos_app::services::LocalDatabaseError> {
/// use std::path::Path;
/// use daidalos_app::services::{LocalDatabase, library_path};
///
/// let database = LocalDatabase::open(&library_path(Path::new("AppData"))).await?;
/// database.close().await;
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone)]
pub struct LocalDatabase {
    pool: SqlitePool,
}

impl LocalDatabase {
    /// Abre o banco em `path`, criando-o se preciso e migrando o que faltar.
    ///
    /// # Errors
    ///
    /// [`LocalDatabaseError`]; um banco de um app mais novo fica intacto.
    pub async fn open(path: &Path) -> Result<Self, LocalDatabaseError> {
        Self::open_with(path, &MIGRATOR).await
    }

    async fn open_with(path: &Path, migrator: &Migrator) -> Result<Self, LocalDatabaseError> {
        create_folder(path)?;
        if path.exists() {
            prepare_existing(path, migrator).await?;
        }
        let pool = connect(path)
            .await
            .map_err(|source| LocalDatabaseError::Open {
                path: path.to_owned(),
                source,
            })?;
        migrator
            .run(&pool)
            .await
            .map_err(|source| LocalDatabaseError::Migrate {
                path: path.to_owned(),
                source,
            })?;
        Ok(Self { pool })
    }

    /// Transação de escrita: pega o lock já no começo, para o que foi lido nela
    /// não mudar antes da gravação (nem por uma segunda janela do app).
    pub(super) async fn write(&self) -> Result<Transaction<'static, Sqlite>, sqlx::Error> {
        self.pool.begin_with("BEGIN IMMEDIATE").await
    }

    /// O `PRAGMA data_version` da conexão: só muda quando **outra** conexão
    /// grava. Vale porque o pool tem uma conexão só, nunca reciclada.
    pub(super) async fn data_version(&self) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar("PRAGMA data_version")
            .fetch_one(&self.pool)
            .await
    }

    pub(super) fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    /// Fecha a conexão e solta o arquivo.
    pub async fn close(&self) {
        self.pool.close().await;
    }

    #[cfg(test)]
    pub(super) async fn in_memory() -> Result<Self, sqlx::Error> {
        let pool = single_connection()
            .connect_with(SqliteConnectOptions::new().in_memory(true))
            .await?;
        MIGRATOR.run(&pool).await?;
        Ok(Self { pool })
    }
}

fn create_folder(path: &Path) -> Result<(), LocalDatabaseError> {
    let Some(folder) = path.parent() else {
        return Ok(());
    };
    std::fs::create_dir_all(folder).map_err(|source| LocalDatabaseError::Directory {
        path: path.to_owned(),
        source,
    })
}

/// Confere o banco que já existe antes de qualquer escrita nele.
async fn prepare_existing(path: &Path, migrator: &Migrator) -> Result<(), LocalDatabaseError> {
    let applied = applied_versions(path)
        .await
        .map_err(|source| LocalDatabaseError::Open {
            path: path.to_owned(),
            source,
        })?;
    refuse_newer(path, &applied, migrator)?;
    let pending = migrator.iter().any(|one| !applied.contains(&one.version));
    if applied.is_empty() || !pending {
        return Ok(());
    }
    back_up(path)
        .await
        .map_err(|source| LocalDatabaseError::Backup {
            path: path.to_owned(),
            source,
        })
}

async fn applied_versions(path: &Path) -> Result<HashSet<i64>, sqlx::Error> {
    let options = SqliteConnectOptions::new().filename(path).read_only(true);
    let mut connection = options.connect().await?;
    let versions = read_versions(&mut connection).await?;
    connection.close().await?;
    Ok(versions.into_iter().collect())
}

async fn read_versions(connection: &mut SqliteConnection) -> Result<Vec<i64>, sqlx::Error> {
    let has_history: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE name = '_sqlx_migrations')",
    )
    .fetch_one(&mut *connection)
    .await?;
    if !has_history {
        return Ok(Vec::new());
    }
    sqlx::query_scalar("SELECT version FROM _sqlx_migrations")
        .fetch_all(connection)
        .await
}

fn refuse_newer(
    path: &Path,
    applied: &HashSet<i64>,
    migrator: &Migrator,
) -> Result<(), LocalDatabaseError> {
    let known: HashSet<i64> = migrator.iter().map(|one| one.version).collect();
    let Some(found) = applied.difference(&known).max() else {
        return Ok(());
    };
    Err(LocalDatabaseError::NewerThanApp {
        path: path.to_owned(),
        found: *found,
        latest: known.into_iter().max().unwrap_or_default(),
    })
}

/// `VACUUM INTO` leva junto o que ainda está no `-wal`; a cópia anterior só é
/// trocada depois de a nova estar completa.
async fn back_up(path: &Path) -> Result<(), sqlx::Error> {
    let target = with_suffix(path, ".bak");
    let partial = with_suffix(path, ".bak.part");
    if partial.exists() {
        std::fs::remove_file(&partial)?;
    }
    let mut connection = SqliteConnectOptions::new().filename(path).connect().await?;
    sqlx::query("VACUUM INTO ?")
        .bind(utf8(&partial)?)
        .execute(&mut connection)
        .await?;
    connection.close().await?;
    Ok(std::fs::rename(partial, target)?)
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

fn utf8(path: &Path) -> Result<&str, io::Error> {
    path.to_str().ok_or_else(|| {
        let reason = format!("backup path must be valid UTF-8, got {}", path.display());
        io::Error::new(io::ErrorKind::InvalidData, reason)
    })
}

async fn connect(path: &Path) -> Result<SqlitePool, sqlx::Error> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .foreign_keys(true)
        .busy_timeout(BUSY_TIMEOUT);
    single_connection().connect_with(options).await
}

// A conexão nunca é reciclada: o banco em memória dos testes morreria com ela.
fn single_connection() -> SqlitePoolOptions {
    SqlitePoolOptions::new()
        .max_connections(1)
        .idle_timeout(None)
        .max_lifetime(None)
}

#[cfg(test)]
mod tests;
