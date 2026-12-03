//! Fronteira do banco para as tags: a trait e a implementação em `sqlx`.
//! Toda consulta filtra por `owner_id`; a contagem e o `PUT` só tocam mapas vivos.

use std::future::Future;
use std::pin::Pin;

use daidalos_core::library::TagName;
use sqlx::{AssertSqlSafe, FromRow, PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use super::domain::{MapTagsChange, MapTagsWrite, Tag, TagEntry, TagWrite, is_name_collision};

// Lista e renomear devolvem a mesma forma; a contagem só vê mapas vivos.
const TAG_COLUMNS: &str = "t.id, t.owner_id, t.name, t.created_at, \
     (SELECT count(*) FROM map_tags mt JOIN maps m ON m.id = mt.map_id \
      WHERE mt.tag_id = t.id AND m.deleted_at IS NULL) AS map_count";

const SELECT_TAGS: &str = "FROM tags t WHERE t.owner_id = $1 ORDER BY lower(t.name), t.id";

const INSERT_TAG: &str =
    "INSERT INTO tags (id, owner_id, name, created_at) VALUES ($1, $2, $3, $4)";

const RENAME_TAG: &str = "UPDATE tags t SET name = $3 WHERE t.id = $1 AND t.owner_id = $2";

const DELETE_TAG: &str = "DELETE FROM tags WHERE id = $1 AND owner_id = $2";

// A trava segura o mapa até o commit: apagado no meio, o PUT espera e responde 404.
const LOCK_LIVE_MAP: &str = "SELECT id FROM maps \
     WHERE id = $1 AND owner_id = $2 AND deleted_at IS NULL FOR UPDATE";

// FOR SHARE: a tag não some entre a conferência e o INSERT (a FK estouraria em 500).
const LOCK_OWNED_TAGS: &str = "SELECT id FROM tags WHERE owner_id = $1 AND id = ANY($2) FOR SHARE";

const CLEAR_MAP_TAGS: &str = "DELETE FROM map_tags WHERE map_id = $1";

const LINK_MAP_TAGS: &str = "INSERT INTO map_tags (map_id, tag_id) SELECT $1, unnest($2::uuid[])";

const TOUCH_MAP: &str = "UPDATE maps SET updated_at = $2 WHERE id = $1";

/// Futuro de uma operação do repositório; em caixa para a trait servir como `dyn`.
pub type TagRepositoryFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, TagRepositoryError>> + Send + 'a>>;

/// Onde as tags e as ligações mapa ↔ tag moram.
///
/// # Examples
///
/// ```no_run
/// use std::sync::Arc;
/// use daidalos_server::modules::tags::{PgTagRepository, TagRepository};
///
/// # async fn list(pool: sqlx::PgPool) -> Result<(), daidalos_server::modules::tags::TagRepositoryError> {
/// let tags: Arc<dyn TagRepository> = Arc::new(PgTagRepository::new(pool));
/// assert!(tags.list(uuid::Uuid::nil()).await?.is_empty());
/// # Ok(())
/// # }
/// ```
pub trait TagRepository: Send + Sync {
    /// As tags do dono por `lower(name)`, cada uma com os mapas vivos que a usam.
    ///
    /// # Errors
    ///
    /// [`TagRepositoryError::CorruptRow`] com nome fora da regra; `Database` quando o banco falha.
    fn list(&self, owner_id: Uuid) -> TagRepositoryFuture<'_, Vec<TagEntry>>;

    /// Grava a tag nova; [`TagWrite::NameTaken`] quando o nome já é de outra tag do dono.
    ///
    /// # Errors
    ///
    /// [`TagRepositoryError::Database`] quando o banco recusa por outro motivo.
    fn insert<'a>(&'a self, tag: &'a Tag) -> TagRepositoryFuture<'a, TagWrite>;

    /// Troca o nome da tag do dono; [`TagWrite::Missing`] quando ela não é do dono.
    ///
    /// # Errors
    ///
    /// [`TagRepositoryError::Database`] quando o banco recusa por outro motivo.
    fn rename<'a>(
        &'a self,
        owner_id: Uuid,
        id: Uuid,
        name: &'a TagName,
    ) -> TagRepositoryFuture<'a, TagWrite>;

    /// Apaga a tag do dono e as ligações dela; `false` quando ela não é do dono.
    ///
    /// # Errors
    ///
    /// [`TagRepositoryError::Database`] quando o banco recusa.
    fn delete(&self, owner_id: Uuid, id: Uuid) -> TagRepositoryFuture<'_, bool>;

    /// Numa transação, troca as tags do mapa vivo pelas de `change` e grava o `updated_at`.
    ///
    /// # Errors
    ///
    /// [`TagRepositoryError::Database`] quando o banco recusa (nada muda).
    fn set_map_tags<'a>(
        &'a self,
        change: &'a MapTagsChange,
    ) -> TagRepositoryFuture<'a, MapTagsWrite>;
}

/// Falha do repositório de tags.
///
/// # Examples
///
/// ```
/// use daidalos_server::modules::tags::TagRepositoryError;
///
/// let error = TagRepositoryError::CorruptRow { id: uuid::Uuid::nil(), reason: "x".into() };
/// assert!(error.to_string().contains("x"));
/// ```
#[derive(Debug, thiserror::Error)]
pub enum TagRepositoryError {
    /// Linha que não vira [`TagEntry`] (nome ou contagem fora da regra).
    #[error("tag row {id} is corrupt: {reason}")]
    CorruptRow {
        /// Id da linha.
        id: Uuid,
        /// O que estava fora da regra.
        reason: String,
    },
    /// O banco falhou.
    #[error("the tags query failed: {0}")]
    Database(#[source] sqlx::Error),
}

/// [`TagRepository`] sobre o Postgres.
///
/// # Examples
///
/// ```no_run
/// # fn build(pool: sqlx::PgPool) {
/// let tags = daidalos_server::modules::tags::PgTagRepository::new(pool);
/// # }
/// ```
#[derive(Debug, Clone)]
pub struct PgTagRepository {
    pool: PgPool,
}

impl PgTagRepository {
    /// O repositório sobre o pool do server.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn select_tags(&self, owner_id: Uuid) -> Result<Vec<TagEntry>, TagRepositoryError> {
        let statement = AssertSqlSafe(format!("SELECT {TAG_COLUMNS} {SELECT_TAGS}"));
        let rows: Vec<TagRow> = sqlx::query_as(statement)
            .bind(owner_id)
            .fetch_all(&self.pool)
            .await
            .map_err(TagRepositoryError::Database)?;
        rows.into_iter().map(TagRow::into_entry).collect()
    }

    async fn insert_row(&self, tag: &Tag) -> Result<TagWrite, TagRepositoryError> {
        let inserted = sqlx::query(INSERT_TAG)
            .bind(tag.id)
            .bind(tag.owner_id)
            .bind(tag.name.as_str())
            .bind(tag.created_at)
            .execute(&self.pool)
            .await;
        match inserted {
            Ok(_) => Ok(TagWrite::Saved(TagEntry {
                tag: tag.clone(),
                map_count: 0,
            })),
            Err(error) => name_taken_or_failure(error),
        }
    }

    async fn rename_row(
        &self,
        owner_id: Uuid,
        id: Uuid,
        name: &TagName,
    ) -> Result<TagWrite, TagRepositoryError> {
        let statement = AssertSqlSafe(format!("{RENAME_TAG} RETURNING {TAG_COLUMNS}"));
        let renamed: Result<Option<TagRow>, _> = sqlx::query_as(statement)
            .bind(id)
            .bind(owner_id)
            .bind(name.as_str())
            .fetch_optional(&self.pool)
            .await;
        match renamed {
            Ok(Some(row)) => row.into_entry().map(TagWrite::Saved),
            Ok(None) => Ok(TagWrite::Missing),
            Err(error) => name_taken_or_failure(error),
        }
    }

    async fn delete_row(&self, owner_id: Uuid, id: Uuid) -> Result<bool, TagRepositoryError> {
        sqlx::query(DELETE_TAG)
            .bind(id)
            .bind(owner_id)
            .execute(&self.pool)
            .await
            .map(|done| done.rows_affected() > 0)
            .map_err(TagRepositoryError::Database)
    }

    async fn replace_map_tags(
        &self,
        change: &MapTagsChange,
    ) -> Result<MapTagsWrite, TagRepositoryError> {
        let mut transaction = self
            .pool
            .begin()
            .await
            .map_err(TagRepositoryError::Database)?;
        let refused = refusal_of(&mut transaction, change).await?;
        if refused != MapTagsWrite::Saved {
            return Ok(refused);
        }
        relink(&mut transaction, change).await?;
        transaction
            .commit()
            .await
            .map(|()| MapTagsWrite::Saved)
            .map_err(TagRepositoryError::Database)
    }
}

fn name_taken_or_failure(error: sqlx::Error) -> Result<TagWrite, TagRepositoryError> {
    let constraint = error
        .as_database_error()
        .and_then(|found| found.constraint());
    if is_name_collision(constraint) {
        return Ok(TagWrite::NameTaken);
    }
    Err(TagRepositoryError::Database(error))
}

// Trava o mapa e as tags; devolve `Saved` quando os dois são do dono.
async fn refusal_of(
    connection: &mut PgConnection,
    change: &MapTagsChange,
) -> Result<MapTagsWrite, TagRepositoryError> {
    if !lock_live_map(&mut *connection, change).await? {
        return Ok(MapTagsWrite::MapMissing);
    }
    let owned: Vec<Uuid> = sqlx::query_scalar(LOCK_OWNED_TAGS)
        .bind(change.owner_id)
        .bind(&change.tag_ids)
        .fetch_all(connection)
        .await
        .map_err(TagRepositoryError::Database)?;
    if owned.len() != change.tag_ids.len() {
        return Ok(MapTagsWrite::TagMissing);
    }
    Ok(MapTagsWrite::Saved)
}

async fn lock_live_map(
    connection: &mut PgConnection,
    change: &MapTagsChange,
) -> Result<bool, TagRepositoryError> {
    let map: Option<Uuid> = sqlx::query_scalar(LOCK_LIVE_MAP)
        .bind(change.map_id)
        .bind(change.owner_id)
        .fetch_optional(connection)
        .await
        .map_err(TagRepositoryError::Database)?;
    Ok(map.is_some())
}

async fn relink(
    connection: &mut PgConnection,
    change: &MapTagsChange,
) -> Result<(), TagRepositoryError> {
    run(
        &mut *connection,
        sqlx::query(CLEAR_MAP_TAGS).bind(change.map_id),
    )
    .await?;
    let link = sqlx::query(LINK_MAP_TAGS)
        .bind(change.map_id)
        .bind(&change.tag_ids);
    run(&mut *connection, link).await?;
    let touch = sqlx::query(TOUCH_MAP).bind(change.map_id).bind(change.at);
    run(connection, touch).await
}

async fn run(
    connection: &mut PgConnection,
    query: sqlx::query::Query<'_, sqlx::Postgres, sqlx::postgres::PgArguments>,
) -> Result<(), TagRepositoryError> {
    query
        .execute(connection)
        .await
        .map(|_| ())
        .map_err(TagRepositoryError::Database)
}

impl TagRepository for PgTagRepository {
    fn list(&self, owner_id: Uuid) -> TagRepositoryFuture<'_, Vec<TagEntry>> {
        Box::pin(self.select_tags(owner_id))
    }

    fn insert<'a>(&'a self, tag: &'a Tag) -> TagRepositoryFuture<'a, TagWrite> {
        Box::pin(self.insert_row(tag))
    }

    fn rename<'a>(
        &'a self,
        owner_id: Uuid,
        id: Uuid,
        name: &'a TagName,
    ) -> TagRepositoryFuture<'a, TagWrite> {
        Box::pin(self.rename_row(owner_id, id, name))
    }

    fn delete(&self, owner_id: Uuid, id: Uuid) -> TagRepositoryFuture<'_, bool> {
        Box::pin(self.delete_row(owner_id, id))
    }

    fn set_map_tags<'a>(
        &'a self,
        change: &'a MapTagsChange,
    ) -> TagRepositoryFuture<'a, MapTagsWrite> {
        Box::pin(self.replace_map_tags(change))
    }
}

#[derive(FromRow)]
struct TagRow {
    id: Uuid,
    owner_id: Uuid,
    name: String,
    created_at: OffsetDateTime,
    map_count: i64,
}

impl TagRow {
    fn into_entry(self) -> Result<TagEntry, TagRepositoryError> {
        let corrupt = |reason: String| TagRepositoryError::CorruptRow {
            id: self.id,
            reason,
        };
        let name = TagName::new(&self.name).map_err(|error| corrupt(error.to_string()))?;
        let map_count = u32::try_from(self.map_count).map_err(|_| {
            corrupt(format!(
                "map_count must be 0..=u32::MAX, got {}",
                self.map_count
            ))
        })?;
        let tag = Tag {
            id: self.id,
            owner_id: self.owner_id,
            name,
            created_at: self.created_at,
        };
        Ok(TagEntry { tag, map_count })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str, map_count: i64) -> TagRow {
        TagRow {
            id: Uuid::from_u128(9),
            owner_id: Uuid::from_u128(1),
            name: name.into(),
            created_at: OffsetDateTime::UNIX_EPOCH,
            map_count,
        }
    }

    #[test]
    fn row_becomes_entry_with_its_count() {
        let entry = row("Cidade", 4).into_entry().unwrap();

        assert_eq!(entry.tag.name.as_str(), "Cidade");
        assert_eq!(entry.map_count, 4);
    }

    #[test]
    fn name_out_of_rule_is_corrupt_citing_the_row() {
        let error = row("", 0).into_entry().unwrap_err();

        assert!(error.to_string().contains(&Uuid::from_u128(9).to_string()));
    }

    #[test]
    fn negative_count_is_corrupt_citing_the_value() {
        let error = row("Cidade", -1).into_entry().unwrap_err();

        assert!(error.to_string().contains("got -1"), "{error}");
    }
}
