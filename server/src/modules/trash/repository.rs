//! Fronteira do banco para a lixeira: a trait e a implementação em `sqlx`.
//! Toda consulta filtra por `owner_id` (menos `expired_roots`, do expurgo); só o apagado direto (`trash_root_id` nulo)
//! é item da lixeira, e o que ele levou anda junto.

use std::future::Future;
use std::pin::Pin;

mod rows;
mod statements;

use daidalos_api::trash::TrashKind;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use self::rows::TrashRow;
use self::statements as sql;
use super::domain::{RestoreTarget, TrashEntry, deletion_order, restore_target};

/// Futuro de uma operação do repositório; em caixa para a trait servir como `dyn`.
pub type TrashRepositoryFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, TrashRepositoryError>> + Send + 'a>>;

/// Onde a lixeira mora.
///
/// # Examples
///
/// ```no_run
/// use std::sync::Arc;
/// use daidalos_server::modules::trash::{PgTrashRepository, TrashRepository};
///
/// # async fn list(pool: sqlx::PgPool) -> Result<(), daidalos_server::modules::trash::TrashRepositoryError> {
/// let trash: Arc<dyn TrashRepository> = Arc::new(PgTrashRepository::new(pool));
/// assert!(trash.list(uuid::Uuid::nil()).await?.is_empty());
/// # Ok(())
/// # }
/// ```
pub trait TrashRepository: Send + Sync {
    /// Os itens apagados direto do dono, do mais recente ao mais antigo.
    ///
    /// # Errors
    ///
    /// [`TrashRepositoryError::CorruptRow`] com linha ilegível; `Database` quando o banco falha.
    fn list(&self, owner_id: Uuid) -> TrashRepositoryFuture<'_, Vec<TrashEntry>>;

    /// Numa transação, tira o item e o que ele levou da lixeira; `None` quando
    /// o item não é apagado direto do dono.
    ///
    /// # Errors
    ///
    /// [`TrashRepositoryError::Database`] quando o banco falha (nada fica gravado).
    fn restore(
        &self,
        owner_id: Uuid,
        kind: TrashKind,
        id: Uuid,
    ) -> TrashRepositoryFuture<'_, Option<RestoreTarget>>;

    /// Numa transação, apaga de vez o item e o que ele levou; `false` quando
    /// o item não é apagado direto do dono.
    ///
    /// # Errors
    ///
    /// [`TrashRepositoryError::Database`] quando o banco falha (nada fica apagado).
    fn purge(&self, owner_id: Uuid, kind: TrashKind, id: Uuid) -> TrashRepositoryFuture<'_, bool>;

    /// Numa transação, apaga de vez toda a lixeira do dono.
    ///
    /// # Errors
    ///
    /// [`TrashRepositoryError::Database`] quando o banco falha (nada fica apagado).
    fn empty(&self, owner_id: Uuid) -> TrashRepositoryFuture<'_, ()>;

    /// Os itens apagados direto em `cutoff` ou antes, de **qualquer dono**: os
    /// mapas primeiro, depois as pastas, cada grupo do mais antigo ao mais novo.
    ///
    /// # Errors
    ///
    /// [`TrashRepositoryError::Database`] quando o banco falha.
    fn expired_roots(
        &self,
        cutoff: OffsetDateTime,
    ) -> TrashRepositoryFuture<'_, Vec<ExpiredTrashItem>>;
}

/// Um item da lixeira que passou do prazo, com o dono dele.
///
/// # Examples
///
/// ```
/// use daidalos_api::trash::TrashKind;
/// use daidalos_server::modules::trash::ExpiredTrashItem;
///
/// let item = ExpiredTrashItem { owner_id: uuid::Uuid::nil(), kind: TrashKind::Map, id: uuid::Uuid::nil() };
/// assert_eq!(item.kind, TrashKind::Map);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExpiredTrashItem {
    /// Dono do item.
    pub owner_id: Uuid,
    /// Mapa ou pasta.
    pub kind: TrashKind,
    /// Id do item.
    pub id: Uuid,
}

/// Falha do repositório da lixeira.
///
/// # Examples
///
/// ```
/// use daidalos_server::modules::trash::TrashRepositoryError;
///
/// let error = TrashRepositoryError::CorruptRow { id: uuid::Uuid::nil(), reason: "x".into() };
/// assert!(error.to_string().contains("x"));
/// ```
#[derive(Debug, thiserror::Error)]
pub enum TrashRepositoryError {
    /// Linha que não vira item (tipo, documento, contagem ou árvore fora da regra).
    #[error("trash row {id} is corrupt: {reason}")]
    CorruptRow {
        /// Id da linha.
        id: Uuid,
        /// O que estava fora da regra.
        reason: String,
    },
    /// O banco falhou.
    #[error("the trash query failed: {0}")]
    Database(#[source] sqlx::Error),
}

/// [`TrashRepository`] sobre o Postgres.
///
/// # Examples
///
/// ```no_run
/// # fn build(pool: sqlx::PgPool) {
/// let trash = daidalos_server::modules::trash::PgTrashRepository::new(pool);
/// # }
/// ```
#[derive(Debug, Clone)]
pub struct PgTrashRepository {
    pool: PgPool,
}

impl PgTrashRepository {
    /// O repositório sobre o pool do server.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn select_roots(&self, owner_id: Uuid) -> Result<Vec<TrashEntry>, TrashRepositoryError> {
        let rows: Vec<TrashRow> = sqlx::query_as(sql::LIST)
            .bind(owner_id)
            .fetch_all(&self.pool)
            .await
            .map_err(TrashRepositoryError::Database)?;
        rows.into_iter().map(TrashRow::into_entry).collect()
    }

    async fn restore_rows(
        &self,
        owner_id: Uuid,
        kind: TrashKind,
        id: Uuid,
    ) -> Result<Option<RestoreTarget>, TrashRepositoryError> {
        let mut transaction = self.pool.begin().await.map_err(database)?;
        let Some(origin) = lock_root(&mut transaction, kind, id, owner_id).await? else {
            return Ok(None);
        };
        let live = origin_is_live(&mut transaction, origin, owner_id).await?;
        let target = restore_target(origin, live);
        restore_item(&mut transaction, (kind, id), owner_id, target).await?;
        transaction.commit().await.map_err(database)?;
        Ok(Some(target))
    }

    async fn purge_rows(
        &self,
        owner_id: Uuid,
        kind: TrashKind,
        id: Uuid,
    ) -> Result<bool, TrashRepositoryError> {
        let mut transaction = self.pool.begin().await.map_err(database)?;
        let purged = match kind {
            TrashKind::Map => run(&mut transaction, sql::PURGE_MAP, id, owner_id).await? > 0,
            TrashKind::Folder => purge_folder(&mut transaction, id, owner_id).await?,
        };
        transaction.commit().await.map_err(database)?;
        Ok(purged)
    }

    async fn empty_rows(&self, owner_id: Uuid) -> Result<(), TrashRepositoryError> {
        let mut transaction = self.pool.begin().await.map_err(database)?;
        sqlx::query(sql::PURGE_ROOT_MAPS)
            .bind(owner_id)
            .execute(&mut *transaction)
            .await
            .map_err(database)?;
        let folders: Vec<Uuid> = sqlx::query_scalar(sql::ROOT_FOLDERS)
            .bind(owner_id)
            .fetch_all(&mut *transaction)
            .await
            .map_err(database)?;
        for folder in folders {
            purge_folder(&mut transaction, folder, owner_id).await?;
        }
        transaction.commit().await.map_err(database)
    }

    async fn select_expired(
        &self,
        cutoff: OffsetDateTime,
    ) -> Result<Vec<ExpiredTrashItem>, TrashRepositoryError> {
        let mut expired = self.expired_of(TrashKind::Map, cutoff).await?;
        expired.extend(self.expired_of(TrashKind::Folder, cutoff).await?);
        Ok(expired)
    }

    async fn expired_of(
        &self,
        kind: TrashKind,
        cutoff: OffsetDateTime,
    ) -> Result<Vec<ExpiredTrashItem>, TrashRepositoryError> {
        let statement = match kind {
            TrashKind::Map => sql::EXPIRED_ROOT_MAPS,
            TrashKind::Folder => sql::EXPIRED_ROOT_FOLDERS,
        };
        let rows: Vec<(Uuid, Uuid)> = sqlx::query_as(statement)
            .bind(cutoff)
            .fetch_all(&self.pool)
            .await
            .map_err(database)?;
        let item = |(owner_id, id)| ExpiredTrashItem { owner_id, kind, id };
        Ok(rows.into_iter().map(item).collect())
    }
}

const fn database(error: sqlx::Error) -> TrashRepositoryError {
    TrashRepositoryError::Database(error)
}

/// Executa um comando de `($1 = item, $2 = dono)` e devolve as linhas tocadas.
async fn run(
    connection: &mut PgConnection,
    statement: &'static str,
    id: Uuid,
    owner_id: Uuid,
) -> Result<u64, TrashRepositoryError> {
    sqlx::query(statement)
        .bind(id)
        .bind(owner_id)
        .execute(connection)
        .await
        .map(|done| done.rows_affected())
        .map_err(database)
}

/// Trava o item apagado direto e devolve a pasta de origem dele; `None` fora da lixeira.
async fn lock_root(
    connection: &mut PgConnection,
    kind: TrashKind,
    id: Uuid,
    owner_id: Uuid,
) -> Result<Option<Option<Uuid>>, TrashRepositoryError> {
    let statement = match kind {
        TrashKind::Map => sql::LOCK_ROOT_MAP,
        TrashKind::Folder => sql::LOCK_ROOT_FOLDER,
    };
    sqlx::query_scalar(statement)
        .bind(id)
        .bind(owner_id)
        .fetch_optional(connection)
        .await
        .map_err(database)
}

async fn origin_is_live(
    connection: &mut PgConnection,
    origin: Option<Uuid>,
    owner_id: Uuid,
) -> Result<bool, TrashRepositoryError> {
    let Some(origin) = origin else {
        return Ok(true);
    };
    sqlx::query_scalar(sql::FOLDER_IS_LIVE)
        .bind(origin)
        .bind(owner_id)
        .fetch_one(connection)
        .await
        .map_err(database)
}

/// O item volta (para a raiz quando `target` diz) e, se é pasta, o que ela levou.
async fn restore_item(
    connection: &mut PgConnection,
    (kind, id): (TrashKind, Uuid),
    owner_id: Uuid,
    target: RestoreTarget,
) -> Result<(), TrashRepositoryError> {
    let statement = match kind {
        TrashKind::Map => sql::RESTORE_MAP,
        TrashKind::Folder => sql::RESTORE_FOLDER,
    };
    sqlx::query(statement)
        .bind(id)
        .bind(owner_id)
        .bind(target == RestoreTarget::Root)
        .execute(&mut *connection)
        .await
        .map_err(database)?;
    if kind == TrashKind::Folder {
        run(connection, sql::RESTORE_CARRIED_FOLDERS, id, owner_id).await?;
        run(connection, sql::RESTORE_CARRIED_MAPS, id, owner_id).await?;
    }
    Ok(())
}

/// A pasta apagada direto e o que ela levou: mapas, quem ainda aponta para as
/// pastas (solto na raiz) e as pastas da mais funda para cima, com ela por último.
async fn purge_folder(
    connection: &mut PgConnection,
    root: Uuid,
    owner_id: Uuid,
) -> Result<bool, TrashRepositoryError> {
    if lock_root(connection, TrashKind::Folder, root, owner_id)
        .await?
        .is_none()
    {
        return Ok(false);
    }
    run(connection, sql::PURGE_CARRIED_MAPS, root, owner_id).await?;
    run(connection, sql::DETACH_MAPS, root, owner_id).await?;
    run(connection, sql::DETACH_FOLDERS, root, owner_id).await?;
    delete_folders(connection, root, owner_id).await?;
    Ok(true)
}

/// As pastas da subárvore, da mais funda para cima, com a raiz por último.
async fn delete_folders(
    connection: &mut PgConnection,
    root: Uuid,
    owner_id: Uuid,
) -> Result<(), TrashRepositoryError> {
    let subtree: Vec<(Uuid, Option<Uuid>)> = sqlx::query_as(sql::SUBTREE)
        .bind(root)
        .bind(owner_id)
        .fetch_all(&mut *connection)
        .await
        .map_err(database)?;
    let order = deletion_order(&subtree).map_err(|error| TrashRepositoryError::CorruptRow {
        id: root,
        reason: error.to_string(),
    })?;
    // A raiz por último: as outras apontam para ela pelo `trash_root_id`.
    for folder in order.into_iter().filter(|folder| *folder != root) {
        run(connection, sql::PURGE_FOLDER, folder, owner_id).await?;
    }
    run(connection, sql::PURGE_FOLDER, root, owner_id).await?;
    Ok(())
}

impl TrashRepository for PgTrashRepository {
    fn list(&self, owner_id: Uuid) -> TrashRepositoryFuture<'_, Vec<TrashEntry>> {
        Box::pin(self.select_roots(owner_id))
    }

    fn restore(
        &self,
        owner_id: Uuid,
        kind: TrashKind,
        id: Uuid,
    ) -> TrashRepositoryFuture<'_, Option<RestoreTarget>> {
        Box::pin(self.restore_rows(owner_id, kind, id))
    }

    fn purge(&self, owner_id: Uuid, kind: TrashKind, id: Uuid) -> TrashRepositoryFuture<'_, bool> {
        Box::pin(self.purge_rows(owner_id, kind, id))
    }

    fn empty(&self, owner_id: Uuid) -> TrashRepositoryFuture<'_, ()> {
        Box::pin(self.empty_rows(owner_id))
    }

    fn expired_roots(
        &self,
        cutoff: OffsetDateTime,
    ) -> TrashRepositoryFuture<'_, Vec<ExpiredTrashItem>> {
        Box::pin(self.select_expired(cutoff))
    }
}
