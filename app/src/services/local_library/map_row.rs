//! O mapa vivo entre o banco e os tipos da API: ler a linha (documento migrado
//! pelo core, tags) e gravar as colunas.

use daidalos_api::library::{FolderId, MapId, TagId, UnixMillis};
use daidalos_api::maps::{MapPreview, MapResponse, MapSummary, TagRef};
use daidalos_core::document::MapDocument;
use daidalos_core::library::TagName;
use sqlx::{FromRow, SqliteConnection};

use super::{corrupt_row, query_failed};
use crate::services::LibraryFailure;

const SELECT_LIVE: &str = "SELECT id, folder_id, document, doc_version, created_at, updated_at \
     FROM maps WHERE id = ? AND deleted_at IS NULL";

const SELECT_TAGS: &str = "SELECT t.id, t.name FROM map_tags mt JOIN tags t ON t.id = mt.tag_id \
     WHERE mt.map_id = ? ORDER BY t.name_key, t.id";

const INSERT: &str = "INSERT INTO maps (id, folder_id, name, name_key, document, \
     schema_version, doc_version, created_at, updated_at) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)";

// A data de criação nunca muda; o resto vem do mapa lido na mesma transação.
const UPDATE: &str = "UPDATE maps SET folder_id = ?2, name = ?3, name_key = ?4, \
     document = ?5, schema_version = ?6, doc_version = ?7, updated_at = ?9 \
     WHERE id = ?1 AND created_at = ?8";

#[derive(FromRow)]
pub(super) struct MapRow {
    pub(super) id: String,
    folder_id: Option<String>,
    document: String,
    doc_version: i64,
    created_at: i64,
    updated_at: i64,
}

impl MapRow {
    pub(super) fn into_response(self, tags: Vec<TagRef>) -> Result<MapResponse, LibraryFailure> {
        // O core migra o documento de um schema anterior ao desserializar.
        let document: MapDocument =
            serde_json::from_str(&self.document).map_err(|error| corrupt_row(&self.id, error))?;
        let doc_version =
            u64::try_from(self.doc_version).map_err(|error| corrupt_row(&self.id, error))?;
        let summary = MapSummary {
            id: MapId::new(self.id),
            name: document.name().clone(),
            folder_id: self.folder_id.map(FolderId::new),
            doc_version,
            created_at: UnixMillis::new(self.created_at),
            updated_at: UnixMillis::new(self.updated_at),
            tags,
            preview: MapPreview::of(&document),
        };
        Ok(MapResponse { summary, document })
    }
}

/// O mapa vivo com as tags; `NotFound` se o id não existe ou está na lixeira.
pub(super) async fn find_live(
    connection: &mut SqliteConnection,
    id: &MapId,
) -> Result<MapResponse, LibraryFailure> {
    let row: Option<MapRow> = sqlx::query_as(SELECT_LIVE)
        .bind(id.as_str())
        .fetch_optional(&mut *connection)
        .await
        .map_err(query_failed)?;
    let row = row.ok_or(LibraryFailure::NotFound)?;
    let tags = tags_of(connection, id).await?;
    row.into_response(tags)
}

pub(super) async fn tags_of(
    connection: &mut SqliteConnection,
    map: &MapId,
) -> Result<Vec<TagRef>, LibraryFailure> {
    let rows: Vec<(String, String)> = sqlx::query_as(SELECT_TAGS)
        .bind(map.as_str())
        .fetch_all(connection)
        .await
        .map_err(query_failed)?;
    rows.into_iter()
        .map(|(id, name)| tag_ref(id, &name))
        .collect()
}

fn tag_ref(id: String, name: &str) -> Result<TagRef, LibraryFailure> {
    let name = TagName::new(name).map_err(|error| corrupt_row(&id, error))?;
    Ok(TagRef {
        id: TagId::new(id),
        name,
    })
}

/// Grava um mapa novo; as ligações com tags ficam com quem chama.
pub(super) async fn insert(
    connection: &mut SqliteConnection,
    map: &MapResponse,
) -> Result<(), LibraryFailure> {
    write(connection, INSERT, map).await
}

/// Regrava o mapa que já existe.
pub(super) async fn update(
    connection: &mut SqliteConnection,
    map: &MapResponse,
) -> Result<(), LibraryFailure> {
    write(connection, UPDATE, map).await
}

// O nome da coluna sai sempre do documento: é o mesmo que o resumo mostra.
async fn write(
    connection: &mut SqliteConnection,
    statement: &'static str,
    MapResponse { summary, document }: &MapResponse,
) -> Result<(), LibraryFailure> {
    let id = summary.id.as_str();
    let text = serde_json::to_string(document).map_err(|error| corrupt_row(id, error))?;
    let version = i64::try_from(summary.doc_version).map_err(|error| corrupt_row(id, error))?;
    let name = document.name().as_str();
    sqlx::query(statement)
        .bind(id)
        .bind(summary.folder_id.as_ref().map(FolderId::as_str))
        .bind(name)
        .bind(name.to_lowercase())
        .bind(text)
        .bind(document.schema_version().get())
        .bind(version)
        .bind(summary.created_at.get())
        .bind(summary.updated_at.get())
        .execute(connection)
        .await
        .map(|_| ())
        .map_err(query_failed)
}
