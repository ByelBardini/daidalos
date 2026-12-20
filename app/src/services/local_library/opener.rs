//! A abertura da biblioteca do computador atrás do [`LibraryOpener`]: abre (ou
//! cria) o `library.db`, expurga a lixeira vencida e apaga as miniaturas órfãs.

use std::path::PathBuf;
use std::sync::Arc;

use super::{LocalDatabaseError, LocalLibraryRepository};
use crate::services::{
    IdSource, LibraryFailure, LibraryFuture, LibraryOpener, LibraryRepository, ThumbnailStore,
    ThumbnailStoreError, WallClock,
};

/// O banco local na pasta de dados do usuário.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
/// use daidalos_app::services::{
///     InMemoryThumbnailStore, LibraryOpener, LocalLibraryOpener, SystemWallClock,
///     UuidV7IdSource,
/// };
///
/// let ids = Arc::new(UuidV7IdSource);
/// let thumbnails = Arc::new(InMemoryThumbnailStore::default());
/// let opener = LocalLibraryOpener::in_data_dir(ids, Arc::new(SystemWallClock), thumbnails);
/// let opener: Arc<dyn LibraryOpener> = Arc::new(opener);
/// # drop(opener);
/// ```
#[derive(Clone)]
pub struct LocalLibraryOpener {
    data_dir: Option<PathBuf>,
    ids: Arc<dyn IdSource>,
    clock: Arc<dyn WallClock>,
    thumbnails: Arc<dyn ThumbnailStore>,
}

impl LocalLibraryOpener {
    /// A biblioteca na pasta de dados que o sistema informa.
    ///
    /// # Examples
    ///
    /// Ver [`LocalLibraryOpener`].
    #[must_use]
    pub fn in_data_dir(
        ids: Arc<dyn IdSource>,
        clock: Arc<dyn WallClock>,
        thumbnails: Arc<dyn ThumbnailStore>,
    ) -> Self {
        Self::under(crate::services::data_base(), ids, clock, thumbnails)
    }

    /// A biblioteca sob `data_dir`; sem pasta de dados, a abertura falha.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    /// use daidalos_app::services::{
    ///     InMemoryThumbnailStore, LocalLibraryOpener, SystemWallClock, UuidV7IdSource,
    /// };
    ///
    /// let ids = Arc::new(UuidV7IdSource);
    /// let clock = Arc::new(SystemWallClock);
    /// let thumbnails = Arc::new(InMemoryThumbnailStore::default());
    /// let opener = LocalLibraryOpener::under(None, ids, clock, thumbnails);
    /// # drop(opener);
    /// ```
    #[must_use]
    pub fn under(
        data_dir: Option<PathBuf>,
        ids: Arc<dyn IdSource>,
        clock: Arc<dyn WallClock>,
        thumbnails: Arc<dyn ThumbnailStore>,
    ) -> Self {
        Self {
            data_dir,
            ids,
            clock,
            thumbnails,
        }
    }

    async fn open_library(&self) -> Result<LocalLibraryRepository, LocalDatabaseError> {
        let data_dir = self
            .data_dir
            .as_deref()
            .ok_or(LocalDatabaseError::NoDataDir)?;
        let ids = Arc::clone(&self.ids);
        LocalLibraryRepository::open_under(data_dir, ids, Arc::clone(&self.clock)).await
    }

    /// Miniatura de mapa que saiu do banco sobra no cache. Falha só é
    /// registrada: o cache é derivado e a próxima abertura tenta de novo.
    async fn drop_orphan_thumbnails(&self, library: &LocalLibraryRepository) {
        let ids = match library.map_ids().await {
            Ok(ids) => ids,
            Err(failure) => return unlisted(failure),
        };
        if let Err(error) = self.thumbnails.keep_only(&ids) {
            uncleaned(&error);
        }
    }
}

fn uncleaned(error: &ThumbnailStoreError) {
    tracing::warn!(%error, "orphan thumbnails were not removed");
}

fn unlisted(failure: LibraryFailure) {
    tracing::warn!(%failure, "orphan thumbnails were kept: the map ids were not read");
}

impl LibraryOpener for LocalLibraryOpener {
    fn open(&self) -> LibraryFuture<'_, Arc<dyn LibraryRepository>> {
        Box::pin(async move {
            let library = self.open_library().await.map_err(|error| {
                tracing::error!(%error, "local library did not open");
                LibraryFailure::Storage
            })?;
            // Expurgo que falha não impede o uso: roda de novo na próxima vez.
            if let Err(failure) = library.purge_expired(self.clock.now()).await {
                tracing::warn!(%failure, "expired trash was not purged");
            }
            // Depois do expurgo, para levar as dos mapas que ele apagou.
            self.drop_orphan_thumbnails(&library).await;
            let shared: Arc<dyn LibraryRepository> = Arc::new(library);
            Ok(shared)
        })
    }
}

#[cfg(test)]
mod tests;
