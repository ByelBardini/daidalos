//! Casos de uso das tags: listar com contagem, criar e renomear (nome único por
//! dono sem caixa), apagar e definir o conjunto de tags de um mapa.

use std::sync::Arc;

use daidalos_api::library::{MapId, TagId};
use daidalos_api::maps::{MapSummary, SetMapTagsRequest};
use daidalos_api::tags::{CreateTagRequest, RenameTagRequest, TagListResponse, TagSummary};
use uuid::Uuid;

use super::domain::{MapTagsChange, MapTagsWrite, Tag, TagEntry, tag_uuid, written_entry};
use super::error::TagsError;
use super::repository::TagRepository;
use crate::modules::maps::MapsService;
use crate::ports::{Clock, IdGenerator};

/// As tags de um dono; a resposta sai só depois de o banco gravar.
///
/// # Examples
///
/// ```no_run
/// use std::sync::Arc;
/// use daidalos_server::infrastructure::{SystemClock, UuidV7Generator};
/// use daidalos_server::modules::maps::{MapsService, PgMapRepository};
/// use daidalos_server::modules::tags::{PgTagRepository, TagsService};
///
/// # async fn list(pool: sqlx::PgPool) -> Result<(), Box<dyn std::error::Error>> {
/// let maps = Arc::new(MapsService::new(
///     Arc::new(PgMapRepository::new(pool.clone())),
///     Arc::new(UuidV7Generator),
///     Arc::new(SystemClock),
/// ));
/// let tags = TagsService::new(Arc::new(PgTagRepository::new(pool)), maps, Arc::new(UuidV7Generator), Arc::new(SystemClock));
/// assert!(tags.list(uuid::Uuid::nil()).await?.tags.is_empty());
/// # Ok(())
/// # }
/// ```
pub struct TagsService {
    tags: Arc<dyn TagRepository>,
    maps: Arc<MapsService>,
    ids: Arc<dyn IdGenerator>,
    clock: Arc<dyn Clock>,
}

impl TagsService {
    /// O serviço sobre o repositório, o serviço dos mapas (o resumo do `PUT`), os ids e o relógio.
    #[must_use]
    pub fn new(
        tags: Arc<dyn TagRepository>,
        maps: Arc<MapsService>,
        ids: Arc<dyn IdGenerator>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            tags,
            maps,
            ids,
            clock,
        }
    }

    /// As tags do dono por `lower(name)`, com os mapas vivos de cada uma.
    ///
    /// # Errors
    ///
    /// [`TagsError::Repository`] quando o banco falha.
    pub async fn list(&self, owner_id: Uuid) -> Result<TagListResponse, TagsError> {
        let entries = self.tags.list(owner_id).await?;
        Ok(TagListResponse {
            tags: entries.iter().map(TagEntry::summary).collect(),
        })
    }

    /// Cria a tag, sem mapas.
    ///
    /// # Errors
    ///
    /// [`TagsError::Exists`] quando outra tag do dono tem o mesmo nome sem caixa.
    pub async fn create(
        &self,
        owner_id: Uuid,
        request: &CreateTagRequest,
    ) -> Result<TagSummary, TagsError> {
        let tag = Tag {
            id: self.ids.new_id(),
            owner_id,
            name: request.name.clone(),
            created_at: self.clock.now(),
        };
        let write = self.tags.insert(&tag).await?;
        Ok(written_entry(write, &tag.name, tag.id)?.summary())
    }

    /// Troca o nome; trocar só a caixa do próprio nome passa.
    ///
    /// # Errors
    ///
    /// [`TagsError::NotFound`] para tag que não é do dono, [`TagsError::Exists`]
    /// quando o nome é de outra tag do dono.
    pub async fn rename(
        &self,
        owner_id: Uuid,
        id: &TagId,
        request: &RenameTagRequest,
    ) -> Result<TagSummary, TagsError> {
        let tag = tag_uuid(id)?;
        let write = self.tags.rename(owner_id, tag, &request.name).await?;
        Ok(written_entry(write, &request.name, tag)?.summary())
    }

    /// Apaga a tag e a tira dos mapas; mapa nenhum é apagado.
    ///
    /// # Errors
    ///
    /// [`TagsError::NotFound`] para tag que não é do dono.
    pub async fn delete(&self, owner_id: Uuid, id: &TagId) -> Result<(), TagsError> {
        if !self.tags.delete(owner_id, tag_uuid(id)?).await? {
            return Err(TagsError::tag_not_found(id.as_str()));
        }
        Ok(())
    }

    /// Troca o conjunto de tags do mapa vivo e devolve o resumo com as tags novas.
    /// A `doc_version` fica (a tag não está no documento); o `updated_at` anda.
    ///
    /// # Errors
    ///
    /// [`TagsError::NotFound`] para mapa ou alguma tag que não é do dono (nada muda).
    pub async fn set_map_tags(
        &self,
        owner_id: Uuid,
        id: &MapId,
        request: &SetMapTagsRequest,
    ) -> Result<MapSummary, TagsError> {
        let change = MapTagsChange {
            owner_id,
            map_id: map_uuid(id)?,
            tag_ids: request
                .tag_ids()
                .iter()
                .map(tag_uuid)
                .collect::<Result<_, _>>()?,
            at: self.clock.now(),
        };
        match self.tags.set_map_tags(&change).await? {
            MapTagsWrite::Saved => Ok(self.maps.open(owner_id, id).await?.summary),
            MapTagsWrite::MapMissing => Err(map_not_found(id)),
            MapTagsWrite::TagMissing => Err(TagsError::tag_not_found(joined(request.tag_ids()))),
        }
    }
}

fn map_uuid(id: &MapId) -> Result<Uuid, TagsError> {
    Uuid::parse_str(id.as_str()).map_err(|_| map_not_found(id))
}

fn map_not_found(id: &MapId) -> TagsError {
    TagsError::NotFound {
        kind: "map",
        id: id.as_str().to_owned(),
    }
}

fn joined(ids: &[TagId]) -> String {
    ids.iter().map(TagId::as_str).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests;
