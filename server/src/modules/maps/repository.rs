//! Fronteira do banco para os mapas: a trait e a implementação em `sqlx`.
//! Toda consulta filtra por `owner_id` e só toca o que está vivo (`deleted_at IS NULL`).

use std::future::Future;
use std::pin::Pin;

mod rows;

use daidalos_api::maps::MapSort;
use sqlx::{AssertSqlSafe, PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use self::rows::{MapRow, WrittenMap, written_version};
use super::domain::{ListFilter, StoredMap, like_pattern};

// As tags vêm na mesma consulta (dois ARRAY na mesma ordem), sem uma ida por mapa.
const SELECT_LIVE: &str = "SELECT m.id, m.owner_id, m.folder_id, m.document::text AS document, \
     m.doc_version, m.created_at, m.updated_at, \
     ARRAY(SELECT t.id FROM map_tags mt JOIN tags t ON t.id = mt.tag_id \
           WHERE mt.map_id = m.id ORDER BY lower(t.name), t.id) AS tag_ids, \
     ARRAY(SELECT t.name FROM map_tags mt JOIN tags t ON t.id = mt.tag_id \
           WHERE mt.map_id = m.id ORDER BY lower(t.name), t.id) AS tag_names \
     FROM maps m WHERE m.owner_id = $1 AND m.deleted_at IS NULL";

const FOLDER_IS_LIVE: &str = "SELECT EXISTS (SELECT 1 FROM folders \
     WHERE id = $1 AND owner_id = $2 AND deleted_at IS NULL)";

const TAG_EXISTS: &str = "SELECT EXISTS (SELECT 1 FROM tags WHERE id = $1 AND owner_id = $2)";

// A pasta é conferida no mesmo comando: apagada entre a checagem e a escrita, nada entra.
const INSERT_MAP: &str = "INSERT INTO maps \
     (id, owner_id, folder_id, name, document, schema_version, doc_version, created_at, updated_at) \
     SELECT $1, $2, $3, $4, $5::jsonb, $6, $7, $8, $8 \
     WHERE $3::uuid IS NULL OR EXISTS (SELECT 1 FROM folders \
       WHERE id = $3 AND owner_id = $2 AND deleted_at IS NULL)";

// Tag apagada no meio do caminho fica de fora em vez de estourar a FK.
const INSERT_TAGS: &str = "INSERT INTO map_tags (map_id, tag_id) \
     SELECT $1, id FROM tags WHERE owner_id = $2 AND id = ANY($3)";

// O renomear e o salvar do documento: a condição na versão segura a escrita velha.
const SAVE_VERSIONED: &str = "UPDATE maps SET name = $4, document = $5::jsonb, schema_version = $6, \
     doc_version = $7, updated_at = $8 \
     WHERE id = $1 AND owner_id = $2 AND deleted_at IS NULL AND doc_version = $3";

const MOVE_MAP: &str = "UPDATE maps SET folder_id = $3, updated_at = $4 \
     WHERE id = $1 AND owner_id = $2 AND deleted_at IS NULL \
     AND ($3::uuid IS NULL OR EXISTS (SELECT 1 FROM folders \
       WHERE id = $3 AND owner_id = $2 AND deleted_at IS NULL))";

const TRASH_MAP: &str = "UPDATE maps SET deleted_at = $3, trash_root_id = NULL \
     WHERE id = $1 AND owner_id = $2 AND deleted_at IS NULL";

/// Futuro de uma operação do repositório; em caixa para a trait servir como `dyn`.
pub type MapRepositoryFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, MapRepositoryError>> + Send + 'a>>;

/// Onde os mapas moram.
///
/// # Examples
///
/// ```no_run
/// use std::sync::Arc;
/// use daidalos_api::maps::MapSort;
/// use daidalos_server::modules::maps::{ListFilter, MapRepository, PgMapRepository};
///
/// # async fn list(pool: sqlx::PgPool) -> Result<(), daidalos_server::modules::maps::MapRepositoryError> {
/// let maps: Arc<dyn MapRepository> = Arc::new(PgMapRepository::new(pool));
/// let root = maps.list(uuid::Uuid::nil(), &ListFilter::Root, MapSort::Edited).await?;
/// assert!(root.is_empty());
/// # Ok(())
/// # }
/// ```
pub trait MapRepository: Send + Sync {
    /// Se a pasta é viva do dono.
    ///
    /// # Errors
    ///
    /// [`MapRepositoryError::Database`] quando o banco falha.
    fn folder_is_live(&self, owner_id: Uuid, folder: Uuid) -> MapRepositoryFuture<'_, bool>;

    /// Se a tag é do dono.
    ///
    /// # Errors
    ///
    /// [`MapRepositoryError::Database`] quando o banco falha.
    fn tag_exists(&self, owner_id: Uuid, tag: Uuid) -> MapRepositoryFuture<'_, bool>;

    /// Os mapas vivos do dono no filtro, na ordem pedida (desempate por id).
    ///
    /// # Errors
    ///
    /// [`MapRepositoryError::CorruptRow`] com documento ilegível; `Database` quando o banco falha.
    fn list<'a>(
        &'a self,
        owner_id: Uuid,
        filter: &'a ListFilter,
        sort: MapSort,
    ) -> MapRepositoryFuture<'a, Vec<StoredMap>>;

    /// O mapa vivo do dono, se existe.
    ///
    /// # Errors
    ///
    /// [`MapRepositoryError::CorruptRow`] com documento ilegível; `Database` quando o banco falha.
    fn find_live(&self, owner_id: Uuid, id: Uuid) -> MapRepositoryFuture<'_, Option<StoredMap>>;

    /// Grava o mapa novo com as tags dele; `false` quando a pasta não é viva do dono.
    ///
    /// # Errors
    ///
    /// [`MapRepositoryError::Database`] quando o banco recusa (nada fica gravado).
    fn insert<'a>(&'a self, map: &'a StoredMap) -> MapRepositoryFuture<'a, bool>;

    /// Grava nome, documento, versão e `updated_at` só se o banco ainda está em
    /// `expected` (o renomear e o salvar do documento); `false` quando nenhuma linha bateu.
    ///
    /// # Errors
    ///
    /// [`MapRepositoryError::Database`] quando o banco recusa.
    fn save_versioned<'a>(
        &'a self,
        map: &'a StoredMap,
        expected: u64,
    ) -> MapRepositoryFuture<'a, bool>;

    /// Grava a pasta e o `updated_at` de `moved` (documento e versão ficam);
    /// `false` quando o mapa ou o destino não é vivo do dono.
    ///
    /// # Errors
    ///
    /// [`MapRepositoryError::Database`] quando o banco recusa.
    fn move_to<'a>(&'a self, moved: &'a StoredMap) -> MapRepositoryFuture<'a, bool>;

    /// Manda o mapa para a lixeira em `at`, sem pasta-raiz; `false` quando não é vivo do dono.
    ///
    /// # Errors
    ///
    /// [`MapRepositoryError::Database`] quando o banco recusa.
    fn trash(&self, owner_id: Uuid, id: Uuid, at: OffsetDateTime) -> MapRepositoryFuture<'_, bool>;
}

/// Falha do repositório de mapas.
///
/// # Examples
///
/// ```
/// use daidalos_server::modules::maps::MapRepositoryError;
///
/// let error = MapRepositoryError::CorruptRow { id: uuid::Uuid::nil(), reason: "x".into() };
/// assert!(error.to_string().contains("x"));
/// ```
#[derive(Debug, thiserror::Error)]
pub enum MapRepositoryError {
    /// Linha que não vira [`StoredMap`] (documento ilegível, versão ou tag fora da regra).
    #[error("map row {id} is corrupt: {reason}")]
    CorruptRow {
        /// Id da linha.
        id: Uuid,
        /// O que estava fora da regra.
        reason: String,
    },
    /// O banco falhou.
    #[error("the maps query failed: {0}")]
    Database(#[source] sqlx::Error),
}

/// [`MapRepository`] sobre o Postgres.
///
/// # Examples
///
/// ```no_run
/// # fn build(pool: sqlx::PgPool) {
/// let maps = daidalos_server::modules::maps::PgMapRepository::new(pool);
/// # }
/// ```
#[derive(Debug, Clone)]
pub struct PgMapRepository {
    pool: PgPool,
}

impl PgMapRepository {
    /// O repositório sobre o pool do server.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn exists(
        &self,
        statement: &'static str,
        id: Uuid,
        owner_id: Uuid,
    ) -> Result<bool, MapRepositoryError> {
        sqlx::query_scalar(statement)
            .bind(id)
            .bind(owner_id)
            .fetch_one(&self.pool)
            .await
            .map_err(MapRepositoryError::Database)
    }

    async fn select_list(
        &self,
        owner_id: Uuid,
        filter: &ListFilter,
        sort: MapSort,
    ) -> Result<Vec<StoredMap>, MapRepositoryError> {
        let statement = format!(
            "{SELECT_LIVE} {} ORDER BY {}",
            filter_sql(filter),
            order_sql(sort)
        );
        let query = sqlx::query_as::<_, MapRow>(AssertSqlSafe(statement)).bind(owner_id);
        let query = match filter {
            ListFilter::Root => query,
            ListFilter::Folder(id) | ListFilter::Tag(id) => query.bind(*id),
            ListFilter::Search(text) => query.bind(like_pattern(text)),
        };
        let rows = query
            .fetch_all(&self.pool)
            .await
            .map_err(MapRepositoryError::Database)?;
        rows.into_iter().map(MapRow::into_map).collect()
    }

    async fn select_one(
        &self,
        owner_id: Uuid,
        id: Uuid,
    ) -> Result<Option<StoredMap>, MapRepositoryError> {
        let statement = format!("{SELECT_LIVE} AND m.id = $2");
        let row: Option<MapRow> = sqlx::query_as(AssertSqlSafe(statement))
            .bind(owner_id)
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(MapRepositoryError::Database)?;
        row.map(MapRow::into_map).transpose()
    }

    async fn insert_rows(&self, map: &StoredMap) -> Result<bool, MapRepositoryError> {
        let written = WrittenMap::of(map)?;
        let mut transaction = self
            .pool
            .begin()
            .await
            .map_err(MapRepositoryError::Database)?;
        if insert_map(&mut transaction, map, &written).await? == 0 {
            return Ok(false);
        }
        insert_tags(&mut transaction, map).await?;
        transaction
            .commit()
            .await
            .map(|()| true)
            .map_err(MapRepositoryError::Database)
    }

    async fn update_versioned(
        &self,
        map: &StoredMap,
        expected: u64,
    ) -> Result<bool, MapRepositoryError> {
        let written = WrittenMap::of(map)?;
        let expected = written_version(map.id, expected)?;
        sqlx::query(SAVE_VERSIONED)
            .bind(map.id)
            .bind(map.owner_id)
            .bind(expected)
            .bind(map.document.name().as_str())
            .bind(written.document)
            .bind(written.schema_version)
            .bind(written.doc_version)
            .bind(map.updated_at)
            .execute(&self.pool)
            .await
            .map(|done| done.rows_affected() > 0)
            .map_err(MapRepositoryError::Database)
    }

    async fn update_folder(&self, moved: &StoredMap) -> Result<bool, MapRepositoryError> {
        sqlx::query(MOVE_MAP)
            .bind(moved.id)
            .bind(moved.owner_id)
            .bind(moved.folder_id)
            .bind(moved.updated_at)
            .execute(&self.pool)
            .await
            .map(|done| done.rows_affected() > 0)
            .map_err(MapRepositoryError::Database)
    }

    async fn update_trashed(
        &self,
        owner_id: Uuid,
        id: Uuid,
        at: OffsetDateTime,
    ) -> Result<bool, MapRepositoryError> {
        sqlx::query(TRASH_MAP)
            .bind(id)
            .bind(owner_id)
            .bind(at)
            .execute(&self.pool)
            .await
            .map(|done| done.rows_affected() > 0)
            .map_err(MapRepositoryError::Database)
    }
}

const fn filter_sql(filter: &ListFilter) -> &'static str {
    match filter {
        ListFilter::Root => "AND m.folder_id IS NULL",
        ListFilter::Folder(_) => "AND m.folder_id = $2",
        ListFilter::Tag(_) => {
            "AND EXISTS (SELECT 1 FROM map_tags mt WHERE mt.map_id = m.id AND mt.tag_id = $2)"
        }
        ListFilter::Search(_) => {
            "AND (m.name ILIKE $2 OR EXISTS (SELECT 1 FROM map_tags mt \
             JOIN tags t ON t.id = mt.tag_id WHERE mt.map_id = m.id AND t.name ILIKE $2))"
        }
    }
}

const fn order_sql(sort: MapSort) -> &'static str {
    match sort {
        MapSort::Edited => "m.updated_at DESC, m.id",
        MapSort::Name => "lower(m.name) ASC, m.id",
        MapSort::Created => "m.created_at DESC, m.id",
    }
}

async fn insert_map(
    connection: &mut PgConnection,
    map: &StoredMap,
    written: &WrittenMap,
) -> Result<u64, MapRepositoryError> {
    sqlx::query(INSERT_MAP)
        .bind(map.id)
        .bind(map.owner_id)
        .bind(map.folder_id)
        .bind(map.document.name().as_str())
        .bind(&written.document)
        .bind(written.schema_version)
        .bind(written.doc_version)
        .bind(map.created_at)
        .execute(connection)
        .await
        .map(|done| done.rows_affected())
        .map_err(MapRepositoryError::Database)
}

async fn insert_tags(
    connection: &mut PgConnection,
    map: &StoredMap,
) -> Result<(), MapRepositoryError> {
    if map.tags.is_empty() {
        return Ok(());
    }
    let tag_ids: Vec<Uuid> = map.tags.iter().map(|tag| tag.id).collect();
    sqlx::query(INSERT_TAGS)
        .bind(map.id)
        .bind(map.owner_id)
        .bind(tag_ids)
        .execute(connection)
        .await
        .map(|_| ())
        .map_err(MapRepositoryError::Database)
}

impl MapRepository for PgMapRepository {
    fn folder_is_live(&self, owner_id: Uuid, folder: Uuid) -> MapRepositoryFuture<'_, bool> {
        Box::pin(self.exists(FOLDER_IS_LIVE, folder, owner_id))
    }

    fn tag_exists(&self, owner_id: Uuid, tag: Uuid) -> MapRepositoryFuture<'_, bool> {
        Box::pin(self.exists(TAG_EXISTS, tag, owner_id))
    }

    fn list<'a>(
        &'a self,
        owner_id: Uuid,
        filter: &'a ListFilter,
        sort: MapSort,
    ) -> MapRepositoryFuture<'a, Vec<StoredMap>> {
        Box::pin(self.select_list(owner_id, filter, sort))
    }

    fn find_live(&self, owner_id: Uuid, id: Uuid) -> MapRepositoryFuture<'_, Option<StoredMap>> {
        Box::pin(self.select_one(owner_id, id))
    }

    fn insert<'a>(&'a self, map: &'a StoredMap) -> MapRepositoryFuture<'a, bool> {
        Box::pin(self.insert_rows(map))
    }

    fn save_versioned<'a>(
        &'a self,
        map: &'a StoredMap,
        expected: u64,
    ) -> MapRepositoryFuture<'a, bool> {
        Box::pin(self.update_versioned(map, expected))
    }

    fn move_to<'a>(&'a self, moved: &'a StoredMap) -> MapRepositoryFuture<'a, bool> {
        Box::pin(self.update_folder(moved))
    }

    fn trash(&self, owner_id: Uuid, id: Uuid, at: OffsetDateTime) -> MapRepositoryFuture<'_, bool> {
        Box::pin(self.update_trashed(owner_id, id, at))
    }
}
