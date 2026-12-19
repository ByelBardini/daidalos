//! Os mapas no banco local: criar, abrir, renomear e salvar com `doc_version`,
//! mover, duplicar e mandar para a lixeira, sempre sobre os mapas vivos.

use std::sync::Arc;

use daidalos_api::library::MapId;
use daidalos_api::maps::{
    CreateMapRequest, MapPreview, MapResponse, MapSummary, MoveMapRequest, RenameMapRequest,
    SaveMapDocumentRequest,
};
use daidalos_core::document::MapDocument;
use daidalos_core::library::copy_name;

use super::folders::require_live;
use super::{LocalDatabase, begin, commit, map_row, query_failed};
use crate::services::{IdSource, LibraryFailure, WallClock};

/// Os mapas da biblioteca local.
///
/// # Examples
///
/// ```no_run
/// # async fn create(database: daidalos_app::services::LocalDatabase) {
/// use std::sync::Arc;
/// use daidalos_api::maps::CreateMapRequest;
/// use daidalos_app::services::{LocalMaps, SystemWallClock, UuidV7IdSource};
/// use daidalos_core::library::MapName;
///
/// let maps = LocalMaps::new(database, Arc::new(UuidV7IdSource), Arc::new(SystemWallClock));
/// let request = CreateMapRequest {
///     name: MapName::new("Taverna").expect("name within the limit"),
///     folder_id: None,
/// };
/// let created = maps.create(&request).await;
/// # }
/// ```
#[derive(Clone)]
pub struct LocalMaps {
    pub(super) database: LocalDatabase,
    ids: Arc<dyn IdSource>,
    clock: Arc<dyn WallClock>,
}

impl LocalMaps {
    /// Os mapas sobre o banco, com os ids e o relógio de quem monta.
    #[must_use]
    pub fn new(database: LocalDatabase, ids: Arc<dyn IdSource>, clock: Arc<dyn WallClock>) -> Self {
        Self {
            database,
            ids,
            clock,
        }
    }

    /// Cria um mapa vazio na raiz ou numa pasta viva.
    ///
    /// # Errors
    ///
    /// [`LibraryFailure::NotFound`] quando a pasta não está viva.
    pub async fn create(&self, request: &CreateMapRequest) -> Result<MapSummary, LibraryFailure> {
        let mut transaction = begin(&self.database).await?;
        require_live(&mut transaction, request.folder_id.as_ref()).await?;
        let map = self.empty_map(request);
        map_row::insert(&mut transaction, &map).await?;
        commit(transaction).await?;
        Ok(map.summary)
    }

    /// O resumo e o documento do mapa vivo.
    ///
    /// # Errors
    ///
    /// [`LibraryFailure::NotFound`] quando o id não é de um mapa vivo.
    pub async fn open(&self, id: &MapId) -> Result<MapResponse, LibraryFailure> {
        let pool = self.database.pool();
        let mut connection = pool.acquire().await.map_err(query_failed)?;
        map_row::find_live(&mut connection, id).await
    }

    /// Os ids de todos os mapas do banco, os da lixeira inclusive.
    ///
    /// # Errors
    ///
    /// [`LibraryFailure::Storage`] quando o banco falha.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # async fn ids(maps: daidalos_app::services::LocalMaps) {
    /// let known = maps.all_ids().await;
    /// # }
    /// ```
    pub async fn all_ids(&self) -> Result<Vec<MapId>, LibraryFailure> {
        let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM maps")
            .fetch_all(self.database.pool())
            .await
            .map_err(query_failed)?;
        Ok(ids.into_iter().map(MapId::new).collect())
    }

    /// Renomeia o mapa se a versão pedida é a atual.
    ///
    /// # Errors
    ///
    /// [`LibraryFailure::VersionConflict`] com versão velha;
    /// [`LibraryFailure::NotFound`] sem o mapa vivo.
    pub async fn rename(
        &self,
        id: &MapId,
        request: &RenameMapRequest,
    ) -> Result<MapSummary, LibraryFailure> {
        let name = request.name.clone();
        self.change_document(id, request.doc_version, |document| document.rename(name))
            .await
    }

    /// Troca o documento se a versão pedida é a atual.
    ///
    /// # Errors
    ///
    /// Os mesmos de [`LocalMaps::rename`].
    pub async fn save_document(
        &self,
        id: &MapId,
        request: &SaveMapDocumentRequest,
    ) -> Result<MapSummary, LibraryFailure> {
        let saved = request.document.clone();
        self.change_document(id, request.doc_version, |document| *document = saved)
            .await
    }

    /// Move o mapa para uma pasta viva ou para a raiz; a versão não muda.
    ///
    /// # Errors
    ///
    /// [`LibraryFailure::NotFound`] sem o mapa ou a pasta de destino vivos.
    pub async fn move_to(
        &self,
        id: &MapId,
        request: &MoveMapRequest,
    ) -> Result<MapSummary, LibraryFailure> {
        let mut transaction = begin(&self.database).await?;
        let mut map = map_row::find_live(&mut transaction, id).await?;
        require_live(&mut transaction, request.folder_id.as_ref()).await?;
        map.summary.folder_id.clone_from(&request.folder_id);
        map.summary.updated_at = self.clock.now();
        map_row::update(&mut transaction, &map).await?;
        commit(transaction).await?;
        Ok(map.summary)
    }

    /// Copia o mapa na mesma pasta, com as mesmas tags, na versão 1.
    ///
    /// # Errors
    ///
    /// [`LibraryFailure::NotFound`] sem o mapa vivo.
    pub async fn duplicate(&self, id: &MapId) -> Result<MapSummary, LibraryFailure> {
        let mut transaction = begin(&self.database).await?;
        let source = map_row::find_live(&mut transaction, id).await?;
        let copy = self.copy_of(source);
        map_row::insert(&mut transaction, &copy).await?;
        sqlx::query(COPY_TAGS)
            .bind(copy.summary.id.as_str())
            .bind(id.as_str())
            .execute(&mut *transaction)
            .await
            .map_err(query_failed)?;
        commit(transaction).await?;
        Ok(copy.summary)
    }

    /// Manda o mapa para a lixeira.
    ///
    /// # Errors
    ///
    /// [`LibraryFailure::NotFound`] sem o mapa vivo.
    pub async fn trash(&self, id: &MapId) -> Result<(), LibraryFailure> {
        let done = sqlx::query(TRASH)
            .bind(id.as_str())
            .bind(self.clock.now().get())
            .execute(self.database.pool())
            .await
            .map_err(query_failed)?;
        if done.rows_affected() == 0 {
            return Err(LibraryFailure::NotFound);
        }
        Ok(())
    }

    fn empty_map(&self, request: &CreateMapRequest) -> MapResponse {
        let document = MapDocument::new(request.name.clone());
        let now = self.clock.now();
        let summary = MapSummary {
            id: self.ids.map_id(),
            name: request.name.clone(),
            folder_id: request.folder_id.clone(),
            doc_version: 1,
            created_at: now,
            updated_at: now,
            tags: Vec::new(),
            preview: MapPreview::of(&document),
        };
        MapResponse { summary, document }
    }

    fn copy_of(&self, mut map: MapResponse) -> MapResponse {
        map.document.rename(copy_name(map.document.name()));
        let now = self.clock.now();
        map.summary.id = self.ids.map_id();
        map.summary.name = map.document.name().clone();
        map.summary.doc_version = 1;
        map.summary.created_at = now;
        map.summary.updated_at = now;
        map
    }

    /// Aplica a mudança só se `expected` ainda é a versão gravada.
    async fn change_document(
        &self,
        id: &MapId,
        expected: u64,
        change: impl FnOnce(&mut MapDocument) + Send,
    ) -> Result<MapSummary, LibraryFailure> {
        let mut transaction = begin(&self.database).await?;
        let mut map = map_row::find_live(&mut transaction, id).await?;
        if map.summary.doc_version != expected {
            return Err(LibraryFailure::VersionConflict);
        }
        change(&mut map.document);
        map.summary.name = map.document.name().clone();
        map.summary.preview = MapPreview::of(&map.document);
        map.summary.doc_version = expected.saturating_add(1);
        map.summary.updated_at = self.clock.now();
        map_row::update(&mut transaction, &map).await?;
        commit(transaction).await?;
        Ok(map.summary)
    }
}

const COPY_TAGS: &str =
    "INSERT INTO map_tags (map_id, tag_id) SELECT ?1, tag_id FROM map_tags WHERE map_id = ?2";

const TRASH: &str = "UPDATE maps SET deleted_at = ?2, trash_root_id = NULL \
     WHERE id = ?1 AND deleted_at IS NULL";

#[cfg(test)]
mod tests;
