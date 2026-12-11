//! A lixeira local: listar, restaurar, apagar de vez, esvaziar e expurgar o que
//! passou de 30 dias. Item da lixeira é o apagado direto (`trash_root_id` nulo).

use daidalos_api::library::UnixMillis;
use daidalos_api::maps::MapPreview;
use daidalos_api::trash::{
    RestoreResponse, RestoredTo, TrashContents, TrashItem, TrashKind, TrashListResponse,
};
use daidalos_core::document::MapDocument;
use daidalos_core::library::FolderTree;
use sqlx::{FromRow, SqliteConnection};

use super::folders::is_live;
use super::{LocalDatabase, begin, commit, corrupt_row, query_failed};
use crate::services::LibraryFailure;

mod statements;

use self::statements as sql;

/// Quanto um item fica na lixeira antes do expurgo (30 dias).
const RETENTION_MILLIS: i64 = 30 * 24 * 60 * 60 * 1000;

/// A lixeira da biblioteca local.
///
/// # Examples
///
/// ```no_run
/// # async fn empty(database: daidalos_app::services::LocalDatabase) {
/// let trash = daidalos_app::services::LocalTrash::new(database);
/// let emptied = trash.empty().await;
/// # }
/// ```
#[derive(Clone)]
pub struct LocalTrash {
    database: LocalDatabase,
}

/// Quantos itens o expurgo apagou de vez.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::PurgeReport;
///
/// assert_eq!(PurgeReport::default(), PurgeReport { maps: 0, folders: 0 });
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PurgeReport {
    /// Mapas apagados sozinhos.
    pub maps: u32,
    /// Pastas apagadas, com o que levavam.
    pub folders: u32,
}

impl PurgeReport {
    const fn count(&mut self, kind: TrashKind) {
        match kind {
            TrashKind::Map => self.maps = self.maps.saturating_add(1),
            TrashKind::Folder => self.folders = self.folders.saturating_add(1),
        }
    }
}

impl LocalTrash {
    /// A lixeira sobre o banco.
    #[must_use]
    pub fn new(database: LocalDatabase) -> Self {
        Self { database }
    }

    /// Os itens, do apagado mais recente ao mais antigo.
    ///
    /// # Errors
    ///
    /// [`LibraryFailure::Storage`] quando o banco falha.
    pub async fn list(&self) -> Result<TrashListResponse, LibraryFailure> {
        let rows: Vec<TrashRow> = sqlx::query_as(sql::LIST)
            .fetch_all(self.database.pool())
            .await
            .map_err(query_failed)?;
        let items = rows.into_iter().map(TrashRow::into_item);
        Ok(TrashListResponse {
            items: items.collect::<Result<_, _>>()?,
        })
    }

    /// Devolve o item à pasta de origem, ou à raiz se ela não está viva.
    ///
    /// # Errors
    ///
    /// [`LibraryFailure::NotFound`] quando não há esse item na lixeira.
    pub async fn restore(
        &self,
        kind: TrashKind,
        id: &str,
    ) -> Result<RestoreResponse, LibraryFailure> {
        let mut transaction = begin(&self.database).await?;
        let origin = find_item(&mut transaction, kind, id).await?;
        let restored_to = match origin {
            Some(folder) if !is_live(&mut transaction, &folder).await? => RestoredTo::Root,
            _ => RestoredTo::Original,
        };
        restore_item(&mut transaction, (kind, id), restored_to).await?;
        commit(transaction).await?;
        Ok(RestoreResponse { restored_to })
    }

    /// Apaga o item de vez; a pasta leva o que tinha ido junto.
    ///
    /// # Errors
    ///
    /// [`LibraryFailure::NotFound`] quando não há esse item na lixeira.
    pub async fn purge(&self, kind: TrashKind, id: &str) -> Result<(), LibraryFailure> {
        let mut transaction = begin(&self.database).await?;
        find_item(&mut transaction, kind, id).await?;
        purge_item(&mut transaction, kind, id).await?;
        commit(transaction).await
    }

    /// Apaga de vez tudo o que está na lixeira, numa transação.
    ///
    /// # Errors
    ///
    /// [`LibraryFailure::Storage`] quando o banco falha (nada é apagado).
    pub async fn empty(&self) -> Result<(), LibraryFailure> {
        let mut transaction = begin(&self.database).await?;
        let items: Vec<(String, String)> = sqlx::query_as(sql::ROOTS_UNTIL)
            .bind(i64::MAX)
            .fetch_all(&mut *transaction)
            .await
            .map_err(query_failed)?;
        for (kind, id) in items {
            purge_item(&mut transaction, kind_of(&id, &kind)?, &id).await?;
        }
        commit(transaction).await
    }

    /// Apaga de vez o que está na lixeira há 30 dias ou mais em `now`. Um item
    /// que falha é registrado no log e os outros seguem.
    ///
    /// # Errors
    ///
    /// [`LibraryFailure::Storage`] quando nem a lista dos vencidos sai.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # async fn boot(trash: daidalos_app::services::LocalTrash) {
    /// use daidalos_app::services::{SystemWallClock, WallClock};
    ///
    /// let report = trash.purge_expired(SystemWallClock.now()).await;
    /// # }
    /// ```
    pub async fn purge_expired(&self, now: UnixMillis) -> Result<PurgeReport, LibraryFailure> {
        let expired: Vec<(String, String)> = sqlx::query_as(sql::ROOTS_UNTIL)
            .bind(now.get().saturating_sub(RETENTION_MILLIS))
            .fetch_all(self.database.pool())
            .await
            .map_err(query_failed)?;
        let mut report = PurgeReport::default();
        for (kind, id) in expired {
            let kind = kind_of(&id, &kind)?;
            match self.purge(kind, &id).await {
                Ok(()) => report.count(kind),
                Err(error) => log_purge_failure(&id, error),
            }
        }
        Ok(report)
    }
}

// Fora do laço: a expansão do `tracing` estoura o `cognitive_complexity` de quem tem `match`.
fn log_purge_failure(id: &str, error: LibraryFailure) {
    tracing::warn!(%id, %error, "could not purge an expired trash item, the others go on");
}

fn kind_of(id: &str, kind: &str) -> Result<TrashKind, LibraryFailure> {
    match kind {
        "map" => Ok(TrashKind::Map),
        "folder" => Ok(TrashKind::Folder),
        other => Err(corrupt_row(
            id,
            format!("kind must be map or folder, got {other:?}"),
        )),
    }
}

/// A pasta de origem do item (`None` = raiz); `NotFound` fora da lixeira.
async fn find_item(
    connection: &mut SqliteConnection,
    kind: TrashKind,
    id: &str,
) -> Result<Option<String>, LibraryFailure> {
    let statement = match kind {
        TrashKind::Map => sql::FIND_MAP,
        TrashKind::Folder => sql::FIND_FOLDER,
    };
    let origin: Option<Option<String>> = sqlx::query_scalar(statement)
        .bind(id)
        .fetch_optional(connection)
        .await
        .map_err(query_failed)?;
    origin.ok_or(LibraryFailure::NotFound)
}

/// O item volta (para a raiz quando `target` diz) e, se é pasta, o que ela levou.
async fn restore_item(
    connection: &mut SqliteConnection,
    (kind, id): (TrashKind, &str),
    target: RestoredTo,
) -> Result<(), LibraryFailure> {
    let statement = match kind {
        TrashKind::Map => sql::RESTORE_MAP,
        TrashKind::Folder => sql::RESTORE_FOLDER,
    };
    sqlx::query(statement)
        .bind(id)
        .bind(target == RestoredTo::Root)
        .execute(&mut *connection)
        .await
        .map_err(query_failed)?;
    if kind == TrashKind::Folder {
        run(connection, sql::RESTORE_CARRIED_FOLDERS, id).await?;
        run(connection, sql::RESTORE_CARRIED_MAPS, id).await?;
    }
    Ok(())
}

async fn purge_item(
    connection: &mut SqliteConnection,
    kind: TrashKind,
    id: &str,
) -> Result<(), LibraryFailure> {
    match kind {
        TrashKind::Map => run(connection, sql::PURGE_MAP, id).await,
        TrashKind::Folder => purge_folder(connection, id).await,
    }
}

/// Os mapas levados, quem ainda aponta para as pastas (solto na raiz) e as
/// pastas da mais funda para cima: as FKs são `RESTRICT`.
async fn purge_folder(connection: &mut SqliteConnection, root: &str) -> Result<(), LibraryFailure> {
    run(connection, sql::PURGE_CARRIED_MAPS, root).await?;
    run(connection, sql::DETACH_MAPS, root).await?;
    run(connection, sql::DETACH_FOLDERS, root).await?;
    let subtree: Vec<(String, Option<String>)> = sqlx::query_as(sql::SUBTREE)
        .bind(root)
        .fetch_all(&mut *connection)
        .await
        .map_err(query_failed)?;
    for folder in deletion_order(root, &subtree)? {
        run(connection, sql::PURGE_FOLDER, folder).await?;
    }
    Ok(())
}

/// A subárvore com a pasta mais funda primeiro; o pai de fora dela conta como raiz.
fn deletion_order<'a>(
    root: &str,
    folders: &'a [(String, Option<String>)],
) -> Result<Vec<&'a str>, LibraryFailure> {
    let inside = |parent: &&str| folders.iter().any(|(id, _)| id == parent);
    let links = folders
        .iter()
        .map(|(id, parent)| (id.as_str(), parent.as_deref().filter(inside)));
    let tree = FolderTree::new(links).map_err(|error| corrupt_row(root, error))?;
    let mut order: Vec<&str> = folders.iter().map(|(id, _)| id.as_str()).collect();
    order.sort_by_key(|id| std::cmp::Reverse(tree.depth(id)));
    Ok(order)
}

/// Executa um comando cujo único parâmetro é o id do item.
async fn run(
    connection: &mut SqliteConnection,
    statement: &'static str,
    id: &str,
) -> Result<(), LibraryFailure> {
    sqlx::query(statement)
        .bind(id)
        .execute(connection)
        .await
        .map(|_| ())
        .map_err(query_failed)
}

#[derive(FromRow)]
struct TrashRow {
    kind: String,
    id: String,
    name: String,
    origin: Option<String>,
    deleted_at: i64,
    document: Option<String>,
    map_count: i64,
    folder_count: i64,
}

impl TrashRow {
    fn into_item(self) -> Result<TrashItem, LibraryFailure> {
        let kind = kind_of(&self.id, &self.kind)?;
        let preview = self.preview()?;
        let contents = match kind {
            TrashKind::Map => None,
            TrashKind::Folder => Some(self.contents()?),
        };
        Ok(TrashItem {
            kind,
            origin: self.origin,
            deleted_at: UnixMillis::new(self.deleted_at),
            purge_at: UnixMillis::new(self.deleted_at.saturating_add(RETENTION_MILLIS)),
            preview,
            contents,
            id: self.id,
            name: self.name,
        })
    }

    // Só o mapa traz documento na consulta.
    fn preview(&self) -> Result<Option<MapPreview>, LibraryFailure> {
        let Some(text) = self.document.as_deref() else {
            return Ok(None);
        };
        let document: MapDocument =
            serde_json::from_str(text).map_err(|error| corrupt_row(&self.id, error))?;
        Ok(Some(MapPreview::of(&document)))
    }

    fn contents(&self) -> Result<TrashContents, LibraryFailure> {
        let count = |value: i64| u32::try_from(value).map_err(|error| corrupt_row(&self.id, error));
        Ok(TrashContents {
            maps: count(self.map_count)?,
            folders: count(self.folder_count)?,
        })
    }
}

#[cfg(test)]
mod tests;
