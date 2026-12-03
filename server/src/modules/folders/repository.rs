//! Fronteira do banco para as pastas: a trait e a implementação em `sqlx`.
//! Toda consulta filtra por `owner_id` e só toca o que está vivo (`deleted_at IS NULL`).

use std::future::Future;
use std::pin::Pin;

use daidalos_core::library::FolderName;
use sqlx::{FromRow, PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use super::domain::{Folder, FolderEntry, LiveFolders};

const SELECT_LIVE: &str = "SELECT f.id, f.owner_id, f.parent_id, f.name, f.created_at, \
     (SELECT count(*) FROM maps m WHERE m.folder_id = f.id AND m.deleted_at IS NULL) AS map_count, \
     (SELECT count(*) FROM folders c WHERE c.parent_id = f.id AND c.deleted_at IS NULL) AS folder_count \
     FROM folders f WHERE f.owner_id = $1 AND f.deleted_at IS NULL ORDER BY f.created_at, f.id";

const COUNT_ROOT_MAPS: &str =
    "SELECT count(*) FROM maps WHERE owner_id = $1 AND folder_id IS NULL AND deleted_at IS NULL";

const TRASH_ROOT: &str = "UPDATE folders SET deleted_at = $3, trash_root_id = NULL \
     WHERE id = $1 AND owner_id = $2 AND deleted_at IS NULL";

// A subárvore viva sai do banco dentro da transação: uma pasta criada entre a
// leitura e o DELETE vai junto em vez de ficar viva sob uma mãe na lixeira.
const TRASH_DESCENDANTS: &str = "WITH RECURSIVE below AS ( \
       SELECT id FROM folders WHERE parent_id = $1 AND owner_id = $2 AND deleted_at IS NULL \
       UNION ALL \
       SELECT f.id FROM folders f JOIN below ON f.parent_id = below.id \
       WHERE f.owner_id = $2 AND f.deleted_at IS NULL) \
     UPDATE folders SET deleted_at = $3, trash_root_id = $1 WHERE id IN (SELECT id FROM below)";

const TRASH_MAPS: &str = "UPDATE maps SET deleted_at = $3, trash_root_id = $1 \
     WHERE owner_id = $2 AND deleted_at IS NULL AND (folder_id = $1 OR folder_id IN \
       (SELECT id FROM folders WHERE trash_root_id = $1 AND owner_id = $2 AND deleted_at = $3))";

/// Futuro de uma operação do repositório; em caixa para a trait servir como `dyn`.
pub type FolderRepositoryFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, FolderRepositoryError>> + Send + 'a>>;

/// Onde as pastas moram.
///
/// # Examples
///
/// ```no_run
/// use std::sync::Arc;
/// use daidalos_server::modules::folders::{FolderRepository, PgFolderRepository};
///
/// # async fn list(pool: sqlx::PgPool) -> Result<(), daidalos_server::modules::folders::FolderRepositoryError> {
/// let folders: Arc<dyn FolderRepository> = Arc::new(PgFolderRepository::new(pool));
/// let live = folders.list_live(uuid::Uuid::nil()).await?;
/// assert!(live.entries.is_empty());
/// # Ok(())
/// # }
/// ```
pub trait FolderRepository: Send + Sync {
    /// As pastas vivas do dono com as contagens, e os mapas vivos da raiz.
    ///
    /// # Errors
    ///
    /// [`FolderRepositoryError::CorruptRow`] com nome fora da regra; `Database` quando o banco falha.
    fn list_live(&self, owner_id: Uuid) -> FolderRepositoryFuture<'_, LiveFolders>;

    /// Grava a pasta nova.
    ///
    /// # Errors
    ///
    /// [`FolderRepositoryError::Database`] quando o banco recusa.
    fn insert<'a>(&'a self, folder: &'a Folder) -> FolderRepositoryFuture<'a, ()>;

    /// Troca nome e pai da pasta viva do dono; `false` quando ela não existe.
    ///
    /// # Errors
    ///
    /// [`FolderRepositoryError::Database`] quando o banco recusa.
    fn update<'a>(&'a self, folder: &'a Folder) -> FolderRepositoryFuture<'a, bool>;

    /// Numa transação, manda a pasta, as descendentes vivas e os mapas vivos delas
    /// para a lixeira em `at`; `false` quando a pasta não é viva do dono.
    ///
    /// # Errors
    ///
    /// [`FolderRepositoryError::Database`] quando o banco falha (nada fica gravado).
    fn trash_subtree(
        &self,
        owner_id: Uuid,
        root: Uuid,
        at: OffsetDateTime,
    ) -> FolderRepositoryFuture<'_, bool>;
}

/// Falha do repositório de pastas.
///
/// # Examples
///
/// ```
/// use daidalos_server::modules::folders::FolderRepositoryError;
///
/// let error = FolderRepositoryError::CorruptRow { id: uuid::Uuid::nil(), reason: "x".into() };
/// assert!(error.to_string().contains("x"));
/// ```
#[derive(Debug, thiserror::Error)]
pub enum FolderRepositoryError {
    /// Linha que não vira [`Folder`] (nome ou contagem fora da regra).
    #[error("folder row {id} is corrupt: {reason}")]
    CorruptRow {
        /// Id da linha.
        id: Uuid,
        /// O que estava fora da regra.
        reason: String,
    },
    /// O banco falhou.
    #[error("the folders query failed: {0}")]
    Database(#[source] sqlx::Error),
}

/// [`FolderRepository`] sobre o Postgres.
///
/// # Examples
///
/// ```no_run
/// # fn build(pool: sqlx::PgPool) {
/// let folders = daidalos_server::modules::folders::PgFolderRepository::new(pool);
/// # }
/// ```
#[derive(Debug, Clone)]
pub struct PgFolderRepository {
    pool: PgPool,
}

impl PgFolderRepository {
    /// O repositório sobre o pool do server.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn select_live(&self, owner_id: Uuid) -> Result<LiveFolders, FolderRepositoryError> {
        let rows: Vec<FolderRow> = sqlx::query_as(SELECT_LIVE)
            .bind(owner_id)
            .fetch_all(&self.pool)
            .await
            .map_err(FolderRepositoryError::Database)?;
        let root_maps: i64 = sqlx::query_scalar(COUNT_ROOT_MAPS)
            .bind(owner_id)
            .fetch_one(&self.pool)
            .await
            .map_err(FolderRepositoryError::Database)?;
        Ok(LiveFolders {
            entries: rows
                .into_iter()
                .map(FolderRow::into_entry)
                .collect::<Result<_, _>>()?,
            root_map_count: count(owner_id, root_maps)?,
        })
    }

    async fn insert_row(&self, folder: &Folder) -> Result<(), FolderRepositoryError> {
        sqlx::query(
            "INSERT INTO folders (id, owner_id, parent_id, name, created_at) \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(folder.id)
        .bind(folder.owner_id)
        .bind(folder.parent_id)
        .bind(folder.name.as_str())
        .bind(folder.created_at)
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(FolderRepositoryError::Database)
    }

    async fn update_row(&self, folder: &Folder) -> Result<bool, FolderRepositoryError> {
        sqlx::query(
            "UPDATE folders SET name = $3, parent_id = $4 \
             WHERE id = $1 AND owner_id = $2 AND deleted_at IS NULL",
        )
        .bind(folder.id)
        .bind(folder.owner_id)
        .bind(folder.name.as_str())
        .bind(folder.parent_id)
        .execute(&self.pool)
        .await
        .map(|done| done.rows_affected() > 0)
        .map_err(FolderRepositoryError::Database)
    }

    async fn trash_rows(
        &self,
        owner_id: Uuid,
        root: Uuid,
        at: OffsetDateTime,
    ) -> Result<bool, FolderRepositoryError> {
        let mut transaction = self
            .pool
            .begin()
            .await
            .map_err(FolderRepositoryError::Database)?;
        if run_trash(&mut transaction, TRASH_ROOT, (root, owner_id, at)).await? == 0 {
            return Ok(false);
        }
        run_trash(&mut transaction, TRASH_DESCENDANTS, (root, owner_id, at)).await?;
        run_trash(&mut transaction, TRASH_MAPS, (root, owner_id, at)).await?;
        transaction
            .commit()
            .await
            .map(|()| true)
            .map_err(FolderRepositoryError::Database)
    }
}

async fn run_trash(
    connection: &mut PgConnection,
    statement: &'static str,
    (root, owner_id, at): (Uuid, Uuid, OffsetDateTime),
) -> Result<u64, FolderRepositoryError> {
    sqlx::query(statement)
        .bind(root)
        .bind(owner_id)
        .bind(at)
        .execute(connection)
        .await
        .map(|done| done.rows_affected())
        .map_err(FolderRepositoryError::Database)
}

impl FolderRepository for PgFolderRepository {
    fn list_live(&self, owner_id: Uuid) -> FolderRepositoryFuture<'_, LiveFolders> {
        Box::pin(self.select_live(owner_id))
    }

    fn insert<'a>(&'a self, folder: &'a Folder) -> FolderRepositoryFuture<'a, ()> {
        Box::pin(self.insert_row(folder))
    }

    fn update<'a>(&'a self, folder: &'a Folder) -> FolderRepositoryFuture<'a, bool> {
        Box::pin(self.update_row(folder))
    }

    fn trash_subtree(
        &self,
        owner_id: Uuid,
        root: Uuid,
        at: OffsetDateTime,
    ) -> FolderRepositoryFuture<'_, bool> {
        Box::pin(self.trash_rows(owner_id, root, at))
    }
}

#[derive(FromRow)]
struct FolderRow {
    id: Uuid,
    owner_id: Uuid,
    parent_id: Option<Uuid>,
    name: String,
    created_at: OffsetDateTime,
    map_count: i64,
    folder_count: i64,
}

impl FolderRow {
    fn into_entry(self) -> Result<FolderEntry, FolderRepositoryError> {
        let name =
            FolderName::new(&self.name).map_err(|error| FolderRepositoryError::CorruptRow {
                id: self.id,
                reason: error.to_string(),
            })?;
        Ok(FolderEntry {
            map_count: count(self.id, self.map_count)?,
            folder_count: count(self.id, self.folder_count)?,
            folder: Folder {
                id: self.id,
                owner_id: self.owner_id,
                parent_id: self.parent_id,
                name,
                created_at: self.created_at,
            },
        })
    }
}

fn count(id: Uuid, value: i64) -> Result<u32, FolderRepositoryError> {
    u32::try_from(value).map_err(|_| FolderRepositoryError::CorruptRow {
        id,
        reason: format!("count must be 0..=u32::MAX, got {value}"),
    })
}
