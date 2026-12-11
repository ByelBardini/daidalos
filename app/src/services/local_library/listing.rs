//! A lista de mapas: por pasta, por tag ou pela busca, na ordem pedida.

use daidalos_api::library::{FolderId, MapId, TagId};
use daidalos_api::maps::{MapListQuery, MapListResponse, MapScope, MapSort, MapSummary};
use sqlx::{AssertSqlSafe, SqliteConnection};

use super::folders::require_live;
use super::map_row::{self, MapRow};
use super::tags::require_tag;
use super::{LocalMaps, query_failed};
use crate::services::LibraryFailure;

const SELECT: &str = "SELECT id, folder_id, document, doc_version, created_at, updated_at \
     FROM maps m WHERE deleted_at IS NULL";

const IN_ROOT: &str = "folder_id IS NULL";
const IN_FOLDER: &str = "folder_id = ?1";
const WITH_TAG: &str =
    "EXISTS (SELECT 1 FROM map_tags mt WHERE mt.map_id = m.id AND mt.tag_id = ?1)";

// `instr` em vez de LIKE: `%` e `_` digitados são texto comum.
const MATCHING: &str = "(instr(name_key, ?1) > 0 OR EXISTS (SELECT 1 FROM map_tags mt \
     JOIN tags t ON t.id = mt.tag_id WHERE mt.map_id = m.id AND instr(t.name_key, ?1) > 0))";

impl LocalMaps {
    /// Os mapas vivos do escopo, na ordem pedida (desempate por id).
    ///
    /// # Errors
    ///
    /// [`LibraryFailure::NotFound`] quando a pasta não está viva ou a tag não existe.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # async fn root(maps: daidalos_app::services::LocalMaps) {
    /// use daidalos_api::maps::{MapListQuery, MapScope, MapSort};
    ///
    /// let query = MapListQuery { scope: MapScope::Folder(None), sort: MapSort::Name };
    /// let listed = maps.list(&query).await;
    /// # }
    /// ```
    pub async fn list(&self, query: &MapListQuery) -> Result<MapListResponse, LibraryFailure> {
        let pool = self.database.pool();
        let mut connection = pool.acquire().await.map_err(query_failed)?;
        require_scope(&mut connection, &query.scope).await?;
        let rows = select_scope(&mut connection, &query.scope, query.sort).await?;
        let mut maps = summaries(&mut connection, rows).await?;
        if query.sort == MapSort::Name {
            // O SQLite ordena por byte e poria "Árvore" depois de "Zumbi".
            maps.sort_by_cached_key(name_order);
        }
        Ok(MapListResponse { maps })
    }
}

async fn require_scope(
    connection: &mut SqliteConnection,
    scope: &MapScope,
) -> Result<(), LibraryFailure> {
    match scope {
        MapScope::Folder(folder) => require_live(connection, folder.as_ref()).await,
        MapScope::Tag(tag) => require_tag(connection, tag).await,
        MapScope::Search(_) => Ok(()),
    }
}

async fn select_scope(
    connection: &mut SqliteConnection,
    scope: &MapScope,
    sort: MapSort,
) -> Result<Vec<MapRow>, LibraryFailure> {
    let (filter, value) = filter_of(scope);
    // Só entram trechos `const`; o que o usuário digitou vai pelo `bind`.
    let statement = format!("{SELECT} AND {filter} ORDER BY {}", order_sql(sort));
    let query = sqlx::query_as(AssertSqlSafe(statement));
    let query = match value {
        Some(value) => query.bind(value),
        None => query,
    };
    query.fetch_all(connection).await.map_err(query_failed)
}

fn filter_of(scope: &MapScope) -> (&'static str, Option<String>) {
    match scope {
        MapScope::Folder(None) => (IN_ROOT, None),
        MapScope::Folder(folder) => (IN_FOLDER, folder.as_ref().map(FolderId::to_string)),
        MapScope::Tag(tag) => (WITH_TAG, Some(TagId::to_string(tag))),
        MapScope::Search(text) => (MATCHING, Some(text.as_str().to_lowercase())),
    }
}

const fn order_sql(sort: MapSort) -> &'static str {
    match sort {
        MapSort::Edited => "updated_at DESC, id",
        MapSort::Name => "name_key, id",
        MapSort::Created => "created_at DESC, id",
    }
}

async fn summaries(
    connection: &mut SqliteConnection,
    rows: Vec<MapRow>,
) -> Result<Vec<MapSummary>, LibraryFailure> {
    let mut maps = Vec::with_capacity(rows.len());
    for row in rows {
        let id = MapId::new(row.id.clone());
        let tags = map_row::tags_of(connection, &id).await?;
        maps.push(row.into_response(tags)?.summary);
    }
    Ok(maps)
}

/// Chave da ordem por nome: sem caixa nem acento, com o nome e o id no desempate.
fn name_order(map: &MapSummary) -> (String, String, MapId) {
    let lower = map.name.as_str().to_lowercase();
    let plain = lower.chars().map(without_accent).collect();
    (plain, lower, map.id.clone())
}

const fn without_accent(letter: char) -> char {
    match letter {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        other => other,
    }
}

#[cfg(test)]
mod tests;
