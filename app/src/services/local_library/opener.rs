//! A abertura da biblioteca do computador atrás do [`LibraryOpener`]: abre (ou
//! cria) o `library.db` e expurga a lixeira vencida.

use std::path::PathBuf;
use std::sync::Arc;

use super::{LocalDatabaseError, LocalLibraryRepository};
use crate::services::{
    IdSource, LibraryFailure, LibraryFuture, LibraryOpener, LibraryRepository, WallClock,
};

/// O banco local na pasta de dados do usuário.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
/// use daidalos_app::services::{
///     LibraryOpener, LocalLibraryOpener, SystemWallClock, UuidV7IdSource,
/// };
///
/// let ids = Arc::new(UuidV7IdSource);
/// let opener = LocalLibraryOpener::in_data_dir(ids, Arc::new(SystemWallClock));
/// let opener: Arc<dyn LibraryOpener> = Arc::new(opener);
/// # drop(opener);
/// ```
#[derive(Clone)]
pub struct LocalLibraryOpener {
    data_dir: Option<PathBuf>,
    ids: Arc<dyn IdSource>,
    clock: Arc<dyn WallClock>,
}

impl LocalLibraryOpener {
    /// A biblioteca na pasta de dados que o sistema informa.
    ///
    /// # Examples
    ///
    /// Ver [`LocalLibraryOpener`].
    #[must_use]
    pub fn in_data_dir(ids: Arc<dyn IdSource>, clock: Arc<dyn WallClock>) -> Self {
        Self::under(dirs::data_dir(), ids, clock)
    }

    /// A biblioteca sob `data_dir`; sem pasta de dados, a abertura falha.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    /// use daidalos_app::services::{LocalLibraryOpener, SystemWallClock, UuidV7IdSource};
    ///
    /// let ids = Arc::new(UuidV7IdSource);
    /// let opener = LocalLibraryOpener::under(None, ids, Arc::new(SystemWallClock));
    /// # drop(opener);
    /// ```
    #[must_use]
    pub fn under(
        data_dir: Option<PathBuf>,
        ids: Arc<dyn IdSource>,
        clock: Arc<dyn WallClock>,
    ) -> Self {
        Self {
            data_dir,
            ids,
            clock,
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
            let shared: Arc<dyn LibraryRepository> = Arc::new(library);
            Ok(shared)
        })
    }
}

#[cfg(test)]
mod tests;
