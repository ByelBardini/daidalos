//! Casos de uso dos mapas: listar, criar, abrir, renomear e salvar o documento
//! com `doc_version`, mover, duplicar e mandar para a lixeira, sempre sobre os
//! mapas vivos do dono.

use std::sync::Arc;

use daidalos_api::library::{FolderId, MapId};
use daidalos_api::maps::{
    CreateMapRequest, MapListQuery, MapListResponse, MapResponse, MapScope, MapSummary,
    MoveMapRequest, RenameMapRequest, SaveMapDocumentRequest,
};
use uuid::Uuid;

use super::domain::{
    ListFilter, SaveDocumentOutcome, StoredMap, duplicate_of, folder_uuid, map_uuid,
    rename_outcome, save_document_outcome, tag_uuid,
};
use super::error::MapsError;
use super::repository::MapRepository;
use crate::ports::{Clock, IdGenerator};

/// Os mapas de um dono; a resposta sai só depois de o banco gravar.
///
/// # Examples
///
/// ```no_run
/// use std::sync::Arc;
/// use daidalos_api::maps::MapListQuery;
/// use daidalos_server::infrastructure::{SystemClock, UuidV7Generator};
/// use daidalos_server::modules::maps::{MapsService, PgMapRepository};
///
/// # async fn list(pool: sqlx::PgPool) -> Result<(), Box<dyn std::error::Error>> {
/// let maps = MapsService::new(
///     Arc::new(PgMapRepository::new(pool)),
///     Arc::new(UuidV7Generator),
///     Arc::new(SystemClock),
/// );
/// let query = MapListQuery::from_query_pairs(&[("folder".into(), "root".into())])?;
/// let listed = maps.list(uuid::Uuid::nil(), &query).await?;
/// assert!(listed.maps.is_empty());
/// # Ok(())
/// # }
/// ```
pub struct MapsService {
    maps: Arc<dyn MapRepository>,
    ids: Arc<dyn IdGenerator>,
    clock: Arc<dyn Clock>,
}

impl MapsService {
    /// O serviço sobre o repositório, os ids novos e o relógio das datas.
    #[must_use]
    pub fn new(
        maps: Arc<dyn MapRepository>,
        ids: Arc<dyn IdGenerator>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self { maps, ids, clock }
    }

    /// Os mapas vivos do escopo, na ordem pedida.
    ///
    /// # Errors
    ///
    /// [`MapsError::NotFound`] para pasta ou tag que não é do dono; `Repository` quando o banco falha.
    pub async fn list(
        &self,
        owner_id: Uuid,
        query: &MapListQuery,
    ) -> Result<MapListResponse, MapsError> {
        let filter = self.filter_of(owner_id, &query.scope).await?;
        let maps = self.maps.list(owner_id, &filter, query.sort).await?;
        Ok(MapListResponse {
            maps: maps.iter().map(StoredMap::summary).collect(),
        })
    }

    async fn filter_of(&self, owner_id: Uuid, scope: &MapScope) -> Result<ListFilter, MapsError> {
        match scope {
            MapScope::Folder(None) => Ok(ListFilter::Root),
            MapScope::Folder(Some(id)) => {
                let folder = self.live_folder(owner_id, id).await?;
                Ok(ListFilter::Folder(folder))
            }
            MapScope::Tag(id) => {
                let tag = tag_uuid(id)?;
                if !self.maps.tag_exists(owner_id, tag).await? {
                    return Err(MapsError::NotFound {
                        kind: "tag",
                        id: id.as_str().to_owned(),
                    });
                }
                Ok(ListFilter::Tag(tag))
            }
            MapScope::Search(text) => Ok(ListFilter::Search(text.clone())),
        }
    }

    async fn live_folder(&self, owner_id: Uuid, id: &FolderId) -> Result<Uuid, MapsError> {
        let folder = folder_uuid(id)?;
        if !self.maps.folder_is_live(owner_id, folder).await? {
            return Err(folder_not_found(id));
        }
        Ok(folder)
    }

    /// Cria o mapa no esquema atual, versão 1, na pasta pedida (ou na raiz).
    ///
    /// # Errors
    ///
    /// [`MapsError::NotFound`] para pasta que não é viva do dono; `Repository` quando o banco falha.
    pub async fn create(
        &self,
        owner_id: Uuid,
        request: &CreateMapRequest,
    ) -> Result<MapSummary, MapsError> {
        let folder_id = request.folder_id.as_ref().map(folder_uuid).transpose()?;
        let mut map = StoredMap::new(owner_id, self.ids.new_id(), request, self.clock.now());
        map.folder_id = folder_id;
        if self.maps.insert(&map).await? {
            return Ok(map.summary());
        }
        let folder = request
            .folder_id
            .clone()
            .unwrap_or_else(|| FolderId::new("root"));
        Err(folder_not_found(&folder))
    }

    /// O resumo e o documento do mapa vivo do dono.
    ///
    /// # Errors
    ///
    /// [`MapsError::NotFound`] para mapa que não é vivo do dono; `Repository`
    /// quando o banco falha ou o documento é ilegível.
    pub async fn open(&self, owner_id: Uuid, id: &MapId) -> Result<MapResponse, MapsError> {
        let map = self.live_map(owner_id, id).await?;
        Ok(MapResponse {
            summary: map.summary(),
            document: map.document,
        })
    }

    async fn live_map(&self, owner_id: Uuid, id: &MapId) -> Result<StoredMap, MapsError> {
        let map_id = map_uuid(id)?;
        let found = self.maps.find_live(owner_id, map_id).await?;
        found.ok_or_else(|| MapsError::map_not_found(id.as_str()))
    }

    /// Renomeia coluna e documento juntos e sobe a versão; versão velha nunca sobrescreve.
    ///
    /// # Errors
    ///
    /// [`MapsError::NotFound`] para mapa que não é vivo do dono,
    /// [`MapsError::DocVersionConflict`] quando o `doc_version` não é o do banco.
    pub async fn rename(
        &self,
        owner_id: Uuid,
        id: &MapId,
        request: &RenameMapRequest,
    ) -> Result<MapSummary, MapsError> {
        let map_id = map_uuid(id)?;
        let found = self.maps.find_live(owner_id, map_id).await?;
        let outcome = rename_outcome(found.as_ref(), request, self.clock.now());
        let renamed = saved_or_refused(outcome, map_id, request.doc_version)?;
        self.persist_versioned(renamed, request.doc_version).await
    }

    /// Troca o documento inteiro (a coluna `name` segue o nome dele) e sobe a
    /// versão; versão velha nunca sobrescreve. Responde depois de gravar.
    ///
    /// # Errors
    ///
    /// [`MapsError::NotFound`] para mapa que não é vivo do dono (inclusive na
    /// lixeira), [`MapsError::DocVersionConflict`] quando o `doc_version` não é o do banco.
    pub async fn save_document(
        &self,
        owner_id: Uuid,
        id: &MapId,
        request: SaveMapDocumentRequest,
    ) -> Result<MapSummary, MapsError> {
        let map_id = map_uuid(id)?;
        let found = self.maps.find_live(owner_id, map_id).await?;
        let got = request.doc_version;
        let outcome = save_document_outcome(found, request, self.clock.now());
        let saved = saved_or_refused(outcome, map_id, got)?;
        self.persist_versioned(saved, got).await
    }

    async fn persist_versioned(&self, saved: StoredMap, got: u64) -> Result<MapSummary, MapsError> {
        if self.maps.save_versioned(&saved, got).await? {
            return Ok(saved.summary());
        }
        Err(self.lost_race(saved.owner_id, saved.id, got).await)
    }

    // Outra escrita passou entre a leitura e o UPDATE: relê para dizer 404 ou 409.
    async fn lost_race(&self, owner_id: Uuid, map_id: Uuid, got: u64) -> MapsError {
        match self.maps.find_live(owner_id, map_id).await {
            Err(error) => error.into(),
            Ok(None) => MapsError::map_not_found(map_id.to_string()),
            Ok(Some(map)) => MapsError::DocVersionConflict {
                map: map_id,
                current: map.doc_version,
                got,
            },
        }
    }

    /// Move para a pasta pedida (ou para a raiz); documento e versão ficam.
    ///
    /// # Errors
    ///
    /// [`MapsError::NotFound`] para mapa ou destino que não é vivo do dono.
    pub async fn move_to(
        &self,
        owner_id: Uuid,
        id: &MapId,
        request: &MoveMapRequest,
    ) -> Result<MapSummary, MapsError> {
        let mut moved = self.live_map(owner_id, id).await?;
        moved.folder_id = request.folder_id.as_ref().map(folder_uuid).transpose()?;
        moved.updated_at = self.clock.now();
        if !self.maps.move_to(&moved).await? {
            return Err(MapsError::NotFound {
                kind: "map or folder",
                id: format!("{id} -> {:?}", moved.folder_id),
            });
        }
        Ok(moved.summary())
    }

    /// A cópia na mesma pasta, com nome de cópia, versão 1 e as mesmas tags.
    ///
    /// # Errors
    ///
    /// [`MapsError::NotFound`] para mapa que não é vivo do dono.
    pub async fn duplicate(&self, owner_id: Uuid, id: &MapId) -> Result<MapSummary, MapsError> {
        let source = self.live_map(owner_id, id).await?;
        let copy = duplicate_of(&source, self.ids.new_id(), self.clock.now());
        if !self.maps.insert(&copy).await? {
            return Err(MapsError::map_not_found(id.as_str()));
        }
        Ok(copy.summary())
    }

    /// Manda o mapa para a lixeira no instante do relógio.
    ///
    /// # Errors
    ///
    /// [`MapsError::NotFound`] para mapa que não é vivo do dono (inclusive o já apagado).
    pub async fn trash(&self, owner_id: Uuid, id: &MapId) -> Result<(), MapsError> {
        let map_id = map_uuid(id)?;
        if !self.maps.trash(owner_id, map_id, self.clock.now()).await? {
            return Err(MapsError::map_not_found(id.as_str()));
        }
        Ok(())
    }
}

fn saved_or_refused(
    outcome: SaveDocumentOutcome,
    map: Uuid,
    got: u64,
) -> Result<StoredMap, MapsError> {
    match outcome {
        SaveDocumentOutcome::Saved(saved) => Ok(saved),
        SaveDocumentOutcome::Stale { current } => {
            Err(MapsError::DocVersionConflict { map, current, got })
        }
        SaveDocumentOutcome::Missing => Err(MapsError::map_not_found(map.to_string())),
    }
}

fn folder_not_found(id: &FolderId) -> MapsError {
    MapsError::NotFound {
        kind: "folder",
        id: id.as_str().to_owned(),
    }
}

#[cfg(test)]
mod tests;
