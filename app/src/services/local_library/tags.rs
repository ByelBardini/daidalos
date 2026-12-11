//! As tags no banco local: listar com a contagem, criar, renomear, apagar e
//! marcar os mapas. Duas tags não diferem só pela caixa (`name_key`).

use std::sync::Arc;

use daidalos_api::library::{MapId, TagId};
use daidalos_api::maps::{MapSummary, SetMapTagsRequest};
use daidalos_api::tags::{CreateTagRequest, RenameTagRequest, TagListResponse, TagSummary};
use daidalos_core::library::TagName;
use sqlx::SqliteConnection;

use super::{LocalDatabase, begin, commit, corrupt_row, map_row, query_failed};
use crate::services::{IdSource, LibraryFailure, WallClock};

const LIST: &str = "SELECT t.id, t.name, (SELECT count(*) FROM map_tags mt \
       JOIN maps m ON m.id = mt.map_id WHERE mt.tag_id = t.id AND m.deleted_at IS NULL) \
     FROM tags t ORDER BY t.name_key, t.id";

const FIND: &str = "SELECT t.id, t.name, (SELECT count(*) FROM map_tags mt \
       JOIN maps m ON m.id = mt.map_id WHERE mt.tag_id = t.id AND m.deleted_at IS NULL) \
     FROM tags t WHERE t.id = ?";

const EXISTS: &str = "SELECT EXISTS (SELECT 1 FROM tags WHERE id = ?)";

const INSERT: &str = "INSERT INTO tags (id, name, name_key, created_at) VALUES (?, ?, ?, ?)";

const RENAME: &str = "UPDATE tags SET name = ?2, name_key = ?3 WHERE id = ?1";

const DELETE: &str = "DELETE FROM tags WHERE id = ?";

const UNLINK: &str = "DELETE FROM map_tags WHERE map_id = ?";

const LINK: &str = "INSERT INTO map_tags (map_id, tag_id) VALUES (?, ?)";

const TOUCH_MAP: &str = "UPDATE maps SET updated_at = ?2 WHERE id = ?1";

type TagRow = (String, String, i64);

/// As tags da biblioteca local.
///
/// # Examples
///
/// ```no_run
/// # async fn list(database: daidalos_app::services::LocalDatabase) {
/// use std::sync::Arc;
/// use daidalos_app::services::{LocalTags, SystemWallClock, UuidV7IdSource};
///
/// let tags = LocalTags::new(database, Arc::new(UuidV7IdSource), Arc::new(SystemWallClock));
/// let listed = tags.list().await;
/// # }
/// ```
#[derive(Clone)]
pub struct LocalTags {
    database: LocalDatabase,
    ids: Arc<dyn IdSource>,
    clock: Arc<dyn WallClock>,
}

impl LocalTags {
    /// As tags sobre o banco, com os ids e o relógio de quem monta.
    #[must_use]
    pub fn new(database: LocalDatabase, ids: Arc<dyn IdSource>, clock: Arc<dyn WallClock>) -> Self {
        Self {
            database,
            ids,
            clock,
        }
    }

    /// Todas as tags, por nome, com quantos mapas vivos usam cada uma.
    ///
    /// # Errors
    ///
    /// [`LibraryFailure::Storage`] quando o banco falha.
    pub async fn list(&self) -> Result<TagListResponse, LibraryFailure> {
        let rows: Vec<TagRow> = sqlx::query_as(LIST)
            .fetch_all(self.database.pool())
            .await
            .map_err(query_failed)?;
        let tags = rows.into_iter().map(summary).collect::<Result<_, _>>()?;
        Ok(TagListResponse { tags })
    }

    /// Cria uma tag.
    ///
    /// # Errors
    ///
    /// [`LibraryFailure::TagExists`] quando o nome já existe, com qualquer caixa.
    pub async fn create(&self, request: &CreateTagRequest) -> Result<TagSummary, LibraryFailure> {
        let id = self.ids.tag_id();
        sqlx::query(INSERT)
            .bind(id.as_str())
            .bind(request.name.as_str())
            .bind(request.name.folded())
            .bind(self.clock.now().get())
            .execute(self.database.pool())
            .await
            .map_err(refused_name)?;
        Ok(TagSummary {
            id,
            name: request.name.clone(),
            map_count: 0,
        })
    }

    /// Renomeia a tag.
    ///
    /// # Errors
    ///
    /// [`LibraryFailure::NotFound`] sem a tag; [`LibraryFailure::TagExists`] quando
    /// outra tag já tem o nome.
    pub async fn rename(
        &self,
        id: &TagId,
        request: &RenameTagRequest,
    ) -> Result<TagSummary, LibraryFailure> {
        let mut transaction = begin(&self.database).await?;
        sqlx::query(RENAME)
            .bind(id.as_str())
            .bind(request.name.as_str())
            .bind(request.name.folded())
            .execute(&mut *transaction)
            .await
            .map_err(refused_name)?;
        let row: Option<TagRow> = sqlx::query_as(FIND)
            .bind(id.as_str())
            .fetch_optional(&mut *transaction)
            .await
            .map_err(query_failed)?;
        let renamed = summary(row.ok_or(LibraryFailure::NotFound)?)?;
        commit(transaction).await?;
        Ok(renamed)
    }

    /// Apaga a tag e a tira dos mapas.
    ///
    /// # Errors
    ///
    /// [`LibraryFailure::NotFound`] sem a tag.
    pub async fn delete(&self, id: &TagId) -> Result<(), LibraryFailure> {
        let done = sqlx::query(DELETE)
            .bind(id.as_str())
            .execute(self.database.pool())
            .await
            .map_err(query_failed)?;
        if done.rows_affected() == 0 {
            return Err(LibraryFailure::NotFound);
        }
        Ok(())
    }

    /// Troca as tags do mapa; conta como edição, sem mudar a `doc_version`.
    ///
    /// # Errors
    ///
    /// [`LibraryFailure::NotFound`] sem o mapa vivo ou com uma tag desconhecida.
    pub async fn set_map_tags(
        &self,
        id: &MapId,
        request: &SetMapTagsRequest,
    ) -> Result<MapSummary, LibraryFailure> {
        let mut transaction = begin(&self.database).await?;
        map_row::find_live(&mut transaction, id).await?;
        relink(&mut transaction, id, request.tag_ids()).await?;
        sqlx::query(TOUCH_MAP)
            .bind(id.as_str())
            .bind(self.clock.now().get())
            .execute(&mut *transaction)
            .await
            .map_err(query_failed)?;
        let map = map_row::find_live(&mut transaction, id).await?;
        commit(transaction).await?;
        Ok(map.summary)
    }
}

/// Recusa a tag que não existe.
pub(super) async fn require_tag(
    connection: &mut SqliteConnection,
    tag: &TagId,
) -> Result<(), LibraryFailure> {
    let found: bool = sqlx::query_scalar(EXISTS)
        .bind(tag.as_str())
        .fetch_one(connection)
        .await
        .map_err(query_failed)?;
    if found {
        Ok(())
    } else {
        Err(LibraryFailure::NotFound)
    }
}

async fn relink(
    connection: &mut SqliteConnection,
    map: &MapId,
    tags: &[TagId],
) -> Result<(), LibraryFailure> {
    sqlx::query(UNLINK)
        .bind(map.as_str())
        .execute(&mut *connection)
        .await
        .map_err(query_failed)?;
    for tag in tags {
        require_tag(connection, tag).await?;
        sqlx::query(LINK)
            .bind(map.as_str())
            .bind(tag.as_str())
            .execute(&mut *connection)
            .await
            .map_err(query_failed)?;
    }
    Ok(())
}

// O único índice único que um nome pode violar é o de `name_key`.
fn refused_name(error: sqlx::Error) -> LibraryFailure {
    let taken = error
        .as_database_error()
        .is_some_and(sqlx::error::DatabaseError::is_unique_violation);
    if taken {
        return LibraryFailure::TagExists;
    }
    query_failed(error)
}

fn summary((id, name, count): TagRow) -> Result<TagSummary, LibraryFailure> {
    let name = TagName::new(&name).map_err(|error| corrupt_row(&id, error))?;
    let map_count = u32::try_from(count).map_err(|error| corrupt_row(&id, error))?;
    Ok(TagSummary {
        id: TagId::new(id),
        name,
        map_count,
    })
}

#[cfg(test)]
mod tests;
