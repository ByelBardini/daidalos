//! O [`LibraryRepository`] sobre o banco local: só entrega cada chamada da porta
//! ao store que a cumpre.

use std::path::Path;
use std::sync::Arc;

use daidalos_api::folders::{
    CreateFolderRequest, FolderListResponse, FolderSummary, UpdateFolderRequest,
};
use daidalos_api::library::{FolderId, MapId, TagId, UnixMillis};
use daidalos_api::maps::{
    CreateMapRequest, MapListQuery, MapListResponse, MapResponse, MapSummary, MoveMapRequest,
    RenameMapRequest, SaveMapDocumentRequest, SetMapTagsRequest,
};
use daidalos_api::tags::{CreateTagRequest, RenameTagRequest, TagListResponse, TagSummary};
use daidalos_api::trash::{RestoreResponse, TrashKind, TrashListResponse};

use super::{
    LocalDatabase, LocalDatabaseError, LocalFolders, LocalMaps, LocalTags, LocalTrash, PurgeReport,
    library_path,
};
use crate::services::{IdSource, LibraryFailure, LibraryFuture, LibraryRepository, WallClock};

/// A biblioteca do computador atrás da porta que as telas usam.
///
/// # Examples
///
/// ```no_run
/// # fn over(database: daidalos_app::services::LocalDatabase) {
/// use std::sync::Arc;
/// use daidalos_app::services::{
///     LibraryRepository, LocalLibraryRepository, SystemWallClock, UuidV7IdSource,
/// };
///
/// let ids = Arc::new(UuidV7IdSource);
/// let library = LocalLibraryRepository::new(database, ids, Arc::new(SystemWallClock));
/// let repository: Arc<dyn LibraryRepository> = Arc::new(library);
/// # }
/// ```
#[derive(Clone)]
pub struct LocalLibraryRepository {
    database: LocalDatabase,
    maps: LocalMaps,
    folders: LocalFolders,
    tags: LocalTags,
    trash: LocalTrash,
}

impl LocalLibraryRepository {
    /// A biblioteca sobre um banco já aberto, com os ids e o relógio de quem monta.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # fn over(database: daidalos_app::services::LocalDatabase) {
    /// use std::sync::Arc;
    /// use daidalos_app::services::{LocalLibraryRepository, SystemWallClock, UuidV7IdSource};
    ///
    /// let ids = Arc::new(UuidV7IdSource);
    /// let library = LocalLibraryRepository::new(database, ids, Arc::new(SystemWallClock));
    /// # }
    /// ```
    #[must_use]
    pub fn new(database: LocalDatabase, ids: Arc<dyn IdSource>, clock: Arc<dyn WallClock>) -> Self {
        Self {
            maps: LocalMaps::new(database.clone(), ids.clone(), clock.clone()),
            folders: LocalFolders::new(database.clone(), ids.clone(), clock.clone()),
            tags: LocalTags::new(database.clone(), ids, clock),
            trash: LocalTrash::new(database.clone()),
            database,
        }
    }

    /// Abre (ou cria) `library.db` sob a pasta de dados.
    pub(super) async fn open_under(
        data_dir: &Path,
        ids: Arc<dyn IdSource>,
        clock: Arc<dyn WallClock>,
    ) -> Result<Self, LocalDatabaseError> {
        let database = LocalDatabase::open(&library_path(data_dir)).await?;
        Ok(Self::new(database, ids, clock))
    }

    /// Apaga de vez o que passou dos 30 dias de lixeira; roda ao abrir o app.
    ///
    /// # Errors
    ///
    /// [`LibraryFailure::Storage`] quando o banco falha.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # async fn boot(library: daidalos_app::services::LocalLibraryRepository) {
    /// use daidalos_app::services::{SystemWallClock, WallClock};
    ///
    /// let report = library.purge_expired(SystemWallClock.now()).await;
    /// # }
    /// ```
    pub async fn purge_expired(&self, now: UnixMillis) -> Result<PurgeReport, LibraryFailure> {
        self.trash.purge_expired(now).await
    }

    async fn read_change_stamp(&self) -> Result<u64, LibraryFailure> {
        let version = self.database.data_version().await.map_err(|error| {
            tracing::error!(%error, "cannot read the library data_version");
            LibraryFailure::Storage
        })?;
        u64::try_from(version).map_err(|_| LibraryFailure::Storage)
    }

    /// Os ids de todos os mapas, os da lixeira inclusive.
    pub(super) async fn map_ids(&self) -> Result<Vec<MapId>, LibraryFailure> {
        self.maps.all_ids().await
    }
}

impl LibraryRepository for LocalLibraryRepository {
    fn change_stamp(&self) -> LibraryFuture<'_, u64> {
        Box::pin(self.read_change_stamp())
    }

    fn list_maps<'a>(&'a self, query: &'a MapListQuery) -> LibraryFuture<'a, MapListResponse> {
        Box::pin(self.maps.list(query))
    }

    fn create_map<'a>(&'a self, request: &'a CreateMapRequest) -> LibraryFuture<'a, MapSummary> {
        Box::pin(self.maps.create(request))
    }

    fn get_map<'a>(&'a self, id: &'a MapId) -> LibraryFuture<'a, MapResponse> {
        Box::pin(self.maps.open(id))
    }

    fn rename_map<'a>(
        &'a self,
        id: &'a MapId,
        request: &'a RenameMapRequest,
    ) -> LibraryFuture<'a, MapSummary> {
        Box::pin(self.maps.rename(id, request))
    }

    fn save_map_document<'a>(
        &'a self,
        id: &'a MapId,
        request: &'a SaveMapDocumentRequest,
    ) -> LibraryFuture<'a, MapSummary> {
        Box::pin(self.maps.save_document(id, request))
    }

    fn move_map<'a>(
        &'a self,
        id: &'a MapId,
        request: &'a MoveMapRequest,
    ) -> LibraryFuture<'a, MapSummary> {
        Box::pin(self.maps.move_to(id, request))
    }

    fn duplicate_map<'a>(&'a self, id: &'a MapId) -> LibraryFuture<'a, MapSummary> {
        Box::pin(self.maps.duplicate(id))
    }

    fn trash_map<'a>(&'a self, id: &'a MapId) -> LibraryFuture<'a, ()> {
        Box::pin(self.maps.trash(id))
    }

    fn list_folders(&self) -> LibraryFuture<'_, FolderListResponse> {
        Box::pin(self.folders.list())
    }

    fn create_folder<'a>(
        &'a self,
        request: &'a CreateFolderRequest,
    ) -> LibraryFuture<'a, FolderSummary> {
        Box::pin(self.folders.create(request))
    }

    fn update_folder<'a>(
        &'a self,
        id: &'a FolderId,
        request: &'a UpdateFolderRequest,
    ) -> LibraryFuture<'a, FolderSummary> {
        Box::pin(self.folders.update(id, request))
    }

    fn trash_folder<'a>(&'a self, id: &'a FolderId) -> LibraryFuture<'a, ()> {
        Box::pin(self.folders.trash(id))
    }

    fn list_tags(&self) -> LibraryFuture<'_, TagListResponse> {
        Box::pin(self.tags.list())
    }

    fn create_tag<'a>(&'a self, request: &'a CreateTagRequest) -> LibraryFuture<'a, TagSummary> {
        Box::pin(self.tags.create(request))
    }

    fn rename_tag<'a>(
        &'a self,
        id: &'a TagId,
        request: &'a RenameTagRequest,
    ) -> LibraryFuture<'a, TagSummary> {
        Box::pin(self.tags.rename(id, request))
    }

    fn delete_tag<'a>(&'a self, id: &'a TagId) -> LibraryFuture<'a, ()> {
        Box::pin(self.tags.delete(id))
    }

    fn set_map_tags<'a>(
        &'a self,
        id: &'a MapId,
        request: &'a SetMapTagsRequest,
    ) -> LibraryFuture<'a, MapSummary> {
        Box::pin(self.tags.set_map_tags(id, request))
    }

    fn list_trash(&self) -> LibraryFuture<'_, TrashListResponse> {
        Box::pin(self.trash.list())
    }

    fn restore<'a>(&'a self, kind: TrashKind, id: &'a str) -> LibraryFuture<'a, RestoreResponse> {
        Box::pin(self.trash.restore(kind, id))
    }

    fn purge<'a>(&'a self, kind: TrashKind, id: &'a str) -> LibraryFuture<'a, ()> {
        Box::pin(self.trash.purge(kind, id))
    }

    fn empty_trash(&self) -> LibraryFuture<'_, ()> {
        Box::pin(self.trash.empty())
    }
}

#[cfg(test)]
mod tests;
