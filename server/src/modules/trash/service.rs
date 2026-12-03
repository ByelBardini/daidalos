//! Casos de uso da lixeira: listar, restaurar, apagar de vez e esvaziar, sempre
//! sobre os itens apagados direto do dono.

use std::sync::Arc;

use daidalos_api::trash::{RestoreResponse, TrashKind, TrashListResponse};
use time::OffsetDateTime;
use uuid::Uuid;

use super::domain::{TRASH_RETENTION, TrashEntry, item_uuid};
use super::error::TrashError;
use super::repository::{ExpiredTrashItem, TrashRepository, TrashRepositoryError};

/// Quantos itens apagados direto uma volta do expurgo apagou de vez.
///
/// # Examples
///
/// ```
/// use daidalos_server::modules::trash::PurgeReport;
///
/// assert!(PurgeReport::default().is_empty());
/// assert!(!PurgeReport { maps: 1, folders: 0 }.is_empty());
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PurgeReport {
    /// Mapas apagados direto (não conta os que uma pasta levou).
    pub maps: u32,
    /// Pastas apagadas direto (não conta as subpastas que ela levou).
    pub folders: u32,
}

impl PurgeReport {
    /// Nada foi apagado.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.maps == 0 && self.folders == 0
    }

    const fn count(&mut self, kind: TrashKind) {
        match kind {
            TrashKind::Map => self.maps = self.maps.saturating_add(1),
            TrashKind::Folder => self.folders = self.folders.saturating_add(1),
        }
    }
}

/// A lixeira de um dono; a resposta sai só depois de o banco gravar.
///
/// # Examples
///
/// ```no_run
/// use std::sync::Arc;
/// use daidalos_server::modules::trash::{PgTrashRepository, TrashService};
///
/// # async fn list(pool: sqlx::PgPool) -> Result<(), daidalos_server::modules::trash::TrashError> {
/// let trash = TrashService::new(Arc::new(PgTrashRepository::new(pool)));
/// assert!(trash.list(uuid::Uuid::nil()).await?.items.is_empty());
/// # Ok(())
/// # }
/// ```
pub struct TrashService {
    trash: Arc<dyn TrashRepository>,
}

impl TrashService {
    /// O serviço sobre o repositório.
    #[must_use]
    pub fn new(trash: Arc<dyn TrashRepository>) -> Self {
        Self { trash }
    }

    /// Os itens apagados direto do dono, do mais recente ao mais antigo.
    ///
    /// # Errors
    ///
    /// [`TrashError::Repository`] quando o banco falha ou uma linha é ilegível.
    pub async fn list(&self, owner_id: Uuid) -> Result<TrashListResponse, TrashError> {
        let entries = self.trash.list(owner_id).await?;
        Ok(TrashListResponse {
            items: entries.iter().map(TrashEntry::item).collect(),
        })
    }

    /// Tira o item (e o que ele levou) da lixeira; diz se voltou para a origem ou para a raiz.
    ///
    /// # Errors
    ///
    /// [`TrashError::NotFound`] para item fora da lixeira do dono; `Repository` quando o banco falha.
    pub async fn restore(
        &self,
        owner_id: Uuid,
        kind: TrashKind,
        id: &str,
    ) -> Result<RestoreResponse, TrashError> {
        let uuid = item_uuid(kind, id)?;
        let target = self.trash.restore(owner_id, kind, uuid).await?;
        let target = target.ok_or_else(|| TrashError::not_found(kind, id))?;
        Ok(RestoreResponse {
            restored_to: target.restored_to(),
        })
    }

    /// Apaga de vez o item e o que ele levou.
    ///
    /// # Errors
    ///
    /// [`TrashError::NotFound`] para item fora da lixeira do dono; `Repository` quando o banco falha.
    pub async fn purge(&self, owner_id: Uuid, kind: TrashKind, id: &str) -> Result<(), TrashError> {
        let uuid = item_uuid(kind, id)?;
        if !self.trash.purge(owner_id, kind, uuid).await? {
            return Err(TrashError::not_found(kind, id));
        }
        Ok(())
    }

    /// Apaga de vez toda a lixeira do dono.
    ///
    /// # Errors
    ///
    /// [`TrashError::Repository`] quando o banco falha (nada fica apagado).
    pub async fn empty(&self, owner_id: Uuid) -> Result<(), TrashError> {
        Ok(self.trash.empty(owner_id).await?)
    }

    /// Apaga de vez, de **qualquer dono**, o que está na lixeira há
    /// [`TRASH_RETENTION`] em `now`; um item por transação, e a falha de um
    /// vira `warn` sem parar os outros.
    ///
    /// # Errors
    ///
    /// [`TrashError::Repository`] quando o banco falha ao listar os vencidos.
    pub async fn purge_expired(&self, now: OffsetDateTime) -> Result<PurgeReport, TrashError> {
        let cutoff = now.saturating_sub(TRASH_RETENTION);
        let mut report = PurgeReport::default();
        for item in self.trash.expired_roots(cutoff).await? {
            match self.trash.purge(item.owner_id, item.kind, item.id).await {
                Ok(true) => report.count(item.kind),
                // Restaurado ou apagado entre a lista e a transação dele.
                Ok(false) => {}
                Err(error) => log_purge_failure(&item, &error),
            }
        }
        Ok(report)
    }
}

// Fora do laço: a expansão do `tracing` estoura o `cognitive_complexity` de quem tem `match`.
fn log_purge_failure(item: &ExpiredTrashItem, error: &TrashRepositoryError) {
    tracing::warn!(
        id = %item.id,
        owner_id = %item.owner_id,
        kind = ?item.kind,
        %error,
        "could not purge an expired trash item, the others go on"
    );
}

#[cfg(test)]
mod tests;
