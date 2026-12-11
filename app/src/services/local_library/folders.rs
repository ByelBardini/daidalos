//! As pastas no banco local: listar com as contagens, criar, renomear, mover e
//! mandar a subárvore para a lixeira; ciclo e 16 níveis pelo `FolderTree` do core.

use std::sync::Arc;

use daidalos_api::folders::{
    CreateFolderRequest, FolderListResponse, FolderSummary, UpdateFolderRequest,
};
use daidalos_api::library::{FolderId, UnixMillis};
use daidalos_core::library::{FolderMoveError, FolderName, FolderTree};
use sqlx::{FromRow, SqliteConnection};

use super::{LocalDatabase, begin, commit, corrupt_row, query_failed};
use crate::services::{IdSource, LibraryFailure, WallClock};

/// As pastas da biblioteca local.
///
/// # Examples
///
/// ```no_run
/// # async fn list(database: daidalos_app::services::LocalDatabase) {
/// use std::sync::Arc;
/// use daidalos_app::services::{LocalFolders, SystemWallClock, UuidV7IdSource};
///
/// let folders = LocalFolders::new(database, Arc::new(UuidV7IdSource), Arc::new(SystemWallClock));
/// let tree = folders.list().await;
/// # }
/// ```
#[derive(Clone)]
pub struct LocalFolders {
    database: LocalDatabase,
    ids: Arc<dyn IdSource>,
    clock: Arc<dyn WallClock>,
}

impl LocalFolders {
    /// As pastas sobre o banco, com os ids e o relógio de quem monta.
    #[must_use]
    pub fn new(database: LocalDatabase, ids: Arc<dyn IdSource>, clock: Arc<dyn WallClock>) -> Self {
        Self {
            database,
            ids,
            clock,
        }
    }

    /// As pastas vivas, da mais antiga para a mais nova, e os mapas na raiz.
    ///
    /// # Errors
    ///
    /// [`LibraryFailure::Storage`] quando o banco falha.
    pub async fn list(&self) -> Result<FolderListResponse, LibraryFailure> {
        let pool = self.database.pool();
        let mut connection = pool.acquire().await.map_err(query_failed)?;
        read_live(&mut connection).await
    }

    /// Cria uma pasta na raiz ou dentro de uma pasta viva.
    ///
    /// # Errors
    ///
    /// [`LibraryFailure::NotFound`] sem a mãe viva;
    /// [`LibraryFailure::FolderTooDeep`] além de 16 níveis.
    pub async fn create(
        &self,
        request: &CreateFolderRequest,
    ) -> Result<FolderSummary, LibraryFailure> {
        let mut transaction = begin(&self.database).await?;
        let live = read_live(&mut transaction).await?;
        let parent = request.parent_id.as_ref().map(FolderId::as_str);
        tree(&live.folders)?.check_create(parent).map_err(refused)?;
        let folder = FolderSummary {
            id: self.ids.folder_id(),
            parent_id: request.parent_id.clone(),
            name: request.name.clone(),
            map_count: 0,
            folder_count: 0,
        };
        insert(&mut transaction, &folder, self.clock.now()).await?;
        commit(transaction).await?;
        Ok(folder)
    }

    /// Renomeia e/ou move a pasta.
    ///
    /// # Errors
    ///
    /// [`LibraryFailure::NotFound`], [`LibraryFailure::FolderIntoItself`] ou
    /// [`LibraryFailure::FolderTooDeep`].
    pub async fn update(
        &self,
        id: &FolderId,
        request: &UpdateFolderRequest,
    ) -> Result<FolderSummary, LibraryFailure> {
        let mut transaction = begin(&self.database).await?;
        let live = read_live(&mut transaction).await?;
        let changed = updated(&live.folders, id, request)?;
        sqlx::query("UPDATE folders SET name = ?2, parent_id = ?3 WHERE id = ?1")
            .bind(id.as_str())
            .bind(changed.name.as_str())
            .bind(changed.parent_id.as_ref().map(FolderId::as_str))
            .execute(&mut *transaction)
            .await
            .map_err(query_failed)?;
        commit(transaction).await?;
        Ok(changed)
    }

    /// Manda a pasta, as descendentes e os mapas delas para a lixeira.
    ///
    /// # Errors
    ///
    /// [`LibraryFailure::NotFound`] sem a pasta viva.
    pub async fn trash(&self, id: &FolderId) -> Result<(), LibraryFailure> {
        let at = self.clock.now().get();
        let mut transaction = begin(&self.database).await?;
        if mark_trashed(&mut transaction, TRASH_ROOT, id, at).await? == 0 {
            return Err(LibraryFailure::NotFound);
        }
        mark_trashed(&mut transaction, TRASH_DESCENDANTS, id, at).await?;
        mark_trashed(&mut transaction, TRASH_MAPS, id, at).await?;
        commit(transaction).await
    }
}

const SELECT_LIVE: &str = "SELECT f.id, f.parent_id, f.name, \
     (SELECT count(*) FROM maps m WHERE m.folder_id = f.id AND m.deleted_at IS NULL) AS map_count, \
     (SELECT count(*) FROM folders c WHERE c.parent_id = f.id AND c.deleted_at IS NULL) \
       AS folder_count \
     FROM folders f WHERE f.deleted_at IS NULL ORDER BY f.created_at, f.id";

const COUNT_ROOT_MAPS: &str =
    "SELECT count(*) FROM maps WHERE folder_id IS NULL AND deleted_at IS NULL";

const IS_LIVE: &str = "SELECT EXISTS (SELECT 1 FROM folders WHERE id = ? AND deleted_at IS NULL)";

const TRASH_ROOT: &str = "UPDATE folders SET deleted_at = ?2, trash_root_id = NULL \
     WHERE id = ?1 AND deleted_at IS NULL";

// Só desce por pasta viva: o que já estava na lixeira continua um item próprio.
const TRASH_DESCENDANTS: &str = "WITH RECURSIVE below(id) AS ( \
       SELECT id FROM folders WHERE parent_id = ?1 AND deleted_at IS NULL \
       UNION ALL \
       SELECT f.id FROM folders f JOIN below ON f.parent_id = below.id \
       WHERE f.deleted_at IS NULL) \
     UPDATE folders SET deleted_at = ?2, trash_root_id = ?1 WHERE id IN (SELECT id FROM below)";

const TRASH_MAPS: &str = "UPDATE maps SET deleted_at = ?2, trash_root_id = ?1 \
     WHERE deleted_at IS NULL AND (folder_id = ?1 OR folder_id IN \
       (SELECT id FROM folders WHERE trash_root_id = ?1 AND deleted_at = ?2))";

#[derive(FromRow)]
struct FolderRow {
    id: String,
    parent_id: Option<String>,
    name: String,
    map_count: i64,
    folder_count: i64,
}

impl FolderRow {
    fn into_summary(self) -> Result<FolderSummary, LibraryFailure> {
        let name = FolderName::new(&self.name).map_err(|error| corrupt_row(&self.id, error))?;
        Ok(FolderSummary {
            map_count: count(&self.id, self.map_count)?,
            folder_count: count(&self.id, self.folder_count)?,
            id: FolderId::new(self.id),
            parent_id: self.parent_id.map(FolderId::new),
            name,
        })
    }
}

fn count(id: &str, value: i64) -> Result<u32, LibraryFailure> {
    u32::try_from(value)
        .map_err(|_| corrupt_row(id, format!("count must be 0..=u32::MAX, got {value}")))
}

/// Recusa o destino que não é a raiz nem uma pasta viva.
pub(super) async fn require_live(
    connection: &mut SqliteConnection,
    folder: Option<&FolderId>,
) -> Result<(), LibraryFailure> {
    let Some(folder) = folder else {
        return Ok(());
    };
    if is_live(connection, folder.as_str()).await? {
        Ok(())
    } else {
        Err(LibraryFailure::NotFound)
    }
}

/// Se a pasta existe e não está na lixeira.
pub(super) async fn is_live(
    connection: &mut SqliteConnection,
    folder: &str,
) -> Result<bool, LibraryFailure> {
    sqlx::query_scalar(IS_LIVE)
        .bind(folder)
        .fetch_one(connection)
        .await
        .map_err(query_failed)
}

async fn read_live(
    connection: &mut SqliteConnection,
) -> Result<FolderListResponse, LibraryFailure> {
    let rows: Vec<FolderRow> = sqlx::query_as(SELECT_LIVE)
        .fetch_all(&mut *connection)
        .await
        .map_err(query_failed)?;
    let root_maps: i64 = sqlx::query_scalar(COUNT_ROOT_MAPS)
        .fetch_one(connection)
        .await
        .map_err(query_failed)?;
    Ok(FolderListResponse {
        folders: rows
            .into_iter()
            .map(FolderRow::into_summary)
            .collect::<Result<_, _>>()?,
        root_map_count: count("root", root_maps)?,
    })
}

fn tree(folders: &[FolderSummary]) -> Result<FolderTree<&str>, LibraryFailure> {
    let links = folders.iter().map(|folder| {
        let parent = folder.parent_id.as_ref().map(FolderId::as_str);
        (folder.id.as_str(), parent)
    });
    FolderTree::new(links).map_err(|error| corrupt_row("folders", error))
}

/// A pasta com o pedido aplicado, recusando ciclo e profundidade.
fn updated(
    folders: &[FolderSummary],
    id: &FolderId,
    request: &UpdateFolderRequest,
) -> Result<FolderSummary, LibraryFailure> {
    let found = folders.iter().find(|folder| folder.id == *id);
    let mut changed = found.cloned().ok_or(LibraryFailure::NotFound)?;
    if let Some(target) = request.parent_id() {
        tree(folders)?
            .check_move(id.as_str(), target.map(FolderId::as_str))
            .map_err(refused)?;
        changed.parent_id = target.cloned();
    }
    if let Some(name) = request.name() {
        changed.name = name.clone();
    }
    Ok(changed)
}

fn refused(error: FolderMoveError<&str>) -> LibraryFailure {
    match error {
        FolderMoveError::UnknownFolder { .. } => LibraryFailure::NotFound,
        FolderMoveError::IntoItself { .. } => LibraryFailure::FolderIntoItself,
        FolderMoveError::TooDeep { .. } => LibraryFailure::FolderTooDeep,
    }
}

async fn insert(
    connection: &mut SqliteConnection,
    folder: &FolderSummary,
    at: UnixMillis,
) -> Result<(), LibraryFailure> {
    sqlx::query("INSERT INTO folders (id, parent_id, name, created_at) VALUES (?, ?, ?, ?)")
        .bind(folder.id.as_str())
        .bind(folder.parent_id.as_ref().map(FolderId::as_str))
        .bind(folder.name.as_str())
        .bind(at.get())
        .execute(connection)
        .await
        .map(|_| ())
        .map_err(query_failed)
}

async fn mark_trashed(
    connection: &mut SqliteConnection,
    statement: &'static str,
    root: &FolderId,
    at: i64,
) -> Result<u64, LibraryFailure> {
    sqlx::query(statement)
        .bind(root.as_str())
        .bind(at)
        .execute(connection)
        .await
        .map(|done| done.rows_affected())
        .map_err(query_failed)
}

#[cfg(test)]
mod tests;
