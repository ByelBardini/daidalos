//! Casos de uso das pastas: listar, criar, renomear/mover e mandar para a lixeira,
//! sempre sobre as pastas vivas do dono da sessão.

use std::sync::Arc;

use daidalos_api::folders::{
    CreateFolderRequest, FolderListResponse, FolderSummary, UpdateFolderRequest,
};
use daidalos_api::library::FolderId;
use uuid::Uuid;

use super::domain::{Folder, FolderEntry, check_create, folder_uuid, updated};
use super::error::FoldersError;
use super::repository::FolderRepository;
use crate::ports::{Clock, IdGenerator};

/// As pastas de um dono; a resposta sai só depois de o banco gravar.
///
/// # Examples
///
/// ```no_run
/// use std::sync::Arc;
/// use daidalos_server::infrastructure::{SystemClock, UuidV7Generator};
/// use daidalos_server::modules::folders::{FoldersService, PgFolderRepository};
///
/// # async fn list(pool: sqlx::PgPool) -> Result<(), daidalos_server::modules::folders::FoldersError> {
/// let folders = FoldersService::new(
///     Arc::new(PgFolderRepository::new(pool)),
///     Arc::new(UuidV7Generator),
///     Arc::new(SystemClock),
/// );
/// let listed = folders.list(uuid::Uuid::nil()).await?;
/// assert!(listed.folders.is_empty());
/// # Ok(())
/// # }
/// ```
pub struct FoldersService {
    folders: Arc<dyn FolderRepository>,
    ids: Arc<dyn IdGenerator>,
    clock: Arc<dyn Clock>,
}

impl FoldersService {
    /// O serviço sobre o repositório, os ids novos e o relógio da lixeira.
    #[must_use]
    pub fn new(
        folders: Arc<dyn FolderRepository>,
        ids: Arc<dyn IdGenerator>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            folders,
            ids,
            clock,
        }
    }

    /// As pastas vivas do dono, com as contagens dos filhos diretos.
    ///
    /// # Errors
    ///
    /// [`FoldersError::Repository`] quando o banco falha.
    pub async fn list(&self, owner_id: Uuid) -> Result<FolderListResponse, FoldersError> {
        let live = self.folders.list_live(owner_id).await?;
        Ok(FolderListResponse {
            folders: live.entries.iter().map(FolderEntry::summary).collect(),
            root_map_count: live.root_map_count,
        })
    }

    /// Cria a pasta dentro de `parent_id` (ou na raiz).
    ///
    /// # Errors
    ///
    /// [`FoldersError::NotFound`] para pai que não é vivo do dono,
    /// [`FoldersError::TooDeep`] no 17º nível, `Repository` quando o banco falha.
    pub async fn create(
        &self,
        owner_id: Uuid,
        request: &CreateFolderRequest,
    ) -> Result<FolderSummary, FoldersError> {
        let parent_id = request.parent_id.as_ref().map(folder_uuid).transpose()?;
        let live = self.folders.list_live(owner_id).await?;
        check_create(&live.tree()?, parent_id)?;
        let entry = FolderEntry {
            folder: Folder {
                id: self.ids.new_id(),
                owner_id,
                parent_id,
                name: request.name.clone(),
                created_at: self.clock.now(),
            },
            map_count: 0,
            folder_count: 0,
        };
        self.folders.insert(&entry.folder).await?;
        Ok(entry.summary())
    }

    /// Renomeia e/ou move a pasta; a última escrita vence.
    ///
    /// # Errors
    ///
    /// [`FoldersError::NotFound`] para pasta ou destino que não é vivo do dono,
    /// [`FoldersError::IntoItself`] e [`FoldersError::TooDeep`] para destino recusado.
    pub async fn update(
        &self,
        owner_id: Uuid,
        id: &FolderId,
        request: &UpdateFolderRequest,
    ) -> Result<FolderSummary, FoldersError> {
        let folder_id = folder_uuid(id)?;
        let live = self.folders.list_live(owner_id).await?;
        let changed = updated(&live, folder_id, request)?;
        if !self.folders.update(&changed.folder).await? {
            return Err(not_found(id));
        }
        Ok(changed.summary())
    }

    /// Manda a pasta, a subárvore viva e os mapas dela para a lixeira, no instante do relógio.
    ///
    /// # Errors
    ///
    /// [`FoldersError::NotFound`] para pasta que não é viva do dono (inclusive a já
    /// apagada); `Repository` quando o banco falha.
    pub async fn trash(&self, owner_id: Uuid, id: &FolderId) -> Result<(), FoldersError> {
        let folder_id = folder_uuid(id)?;
        let at = self.clock.now();
        if !self.folders.trash_subtree(owner_id, folder_id, at).await? {
            return Err(not_found(id));
        }
        Ok(())
    }
}

fn not_found(id: &FolderId) -> FoldersError {
    FoldersError::NotFound {
        folder: id.as_str().to_owned(),
    }
}

#[cfg(test)]
mod tests;
