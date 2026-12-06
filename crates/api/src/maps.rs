//! `GET /maps`, `POST /maps`, `GET /maps/{id}`, `PATCH /maps/{id}`,
//! `PUT /maps/{id}/folder`, `PUT /maps/{id}/tags` e `PUT /maps/{id}/document`:
//! o resumo do mapa, a query da lista e os pedidos de criar, renomear, mover,
//! marcar e salvar o documento.

mod document;
mod query;

use std::collections::HashSet;
use std::fmt;

use daidalos_core::document::{Color, GridSettings, MapDocument};
use daidalos_core::library::{MAX_TAGS_PER_MAP, MapName, TagName};
use serde::{Deserialize, Serialize};

use crate::library::{FolderId, MapId, TagId, UnixMillis};

pub use document::{MAX_MAP_DOCUMENT_BYTES, SaveMapDocumentRequest};
pub use query::{MapListQuery, MapListQueryError, MapScope, MapSort, SearchText, SearchTextError};

/// O que a miniatura desenha (fundo e grid), tirado do documento.
///
/// # Examples
///
/// ```
/// use daidalos_api::maps::MapPreview;
/// use daidalos_core::document::{DocumentName, MapDocument};
///
/// let map = MapDocument::new(DocumentName::new("Taverna")?);
/// assert_eq!(MapPreview::of(&map).background, map.background());
/// # Ok::<(), daidalos_core::document::DocumentNameError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapPreview {
    /// Cor do fundo.
    pub background: Color,
    /// O grid como o documento o desenha.
    pub grid: GridSettings,
}

impl MapPreview {
    /// Fundo e grid do documento.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_api::maps::MapPreview;
    /// use daidalos_core::document::{DocumentName, MapDocument};
    ///
    /// let map = MapDocument::new(DocumentName::new("Cripta")?);
    /// assert_eq!(MapPreview::of(&map).grid, map.grid());
    /// # Ok::<(), daidalos_core::document::DocumentNameError>(())
    /// ```
    #[must_use]
    pub const fn of(document: &MapDocument) -> Self {
        Self {
            background: document.background(),
            grid: document.grid(),
        }
    }
}

/// Uma tag como o mapa a mostra.
///
/// # Examples
///
/// ```
/// use daidalos_api::library::TagId;
/// use daidalos_api::maps::TagRef;
/// use daidalos_core::library::TagName;
///
/// let tag = TagRef { id: TagId::new("t-1"), name: TagName::new("Cidade")? };
/// assert_eq!(tag.name.as_str(), "Cidade");
/// # Ok::<(), daidalos_core::library::TagNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TagRef {
    /// Id da tag.
    pub id: TagId,
    /// Nome da tag.
    pub name: TagName,
}

/// Um mapa na lista da biblioteca, sem o documento.
///
/// # Examples
///
/// ```
/// use daidalos_api::maps::MapSummary;
///
/// let refused = serde_json::from_str::<MapSummary>(r#"{"id":"m-1","extra":1}"#);
/// assert!(refused.is_err());
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapSummary {
    /// Id do mapa.
    pub id: MapId,
    /// Nome do mapa (o mesmo do documento).
    pub name: MapName,
    /// Pasta do mapa; `None` = raiz.
    pub folder_id: Option<FolderId>,
    /// Versão do documento, para a concorrência otimista.
    pub doc_version: u64,
    /// Quando foi criado.
    pub created_at: UnixMillis,
    /// Quando foi editado pela última vez.
    pub updated_at: UnixMillis,
    /// As tags do mapa.
    pub tags: Vec<TagRef>,
    /// Fundo e grid, para a miniatura.
    pub preview: MapPreview,
}

/// Resposta do `GET /maps`.
///
/// # Examples
///
/// ```
/// use daidalos_api::maps::MapListResponse;
///
/// assert!(MapListResponse { maps: Vec::new() }.maps.is_empty());
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapListResponse {
    /// Os mapas do escopo, na ordem pedida.
    pub maps: Vec<MapSummary>,
}

/// Corpo do `POST /maps`.
///
/// # Examples
///
/// ```
/// use daidalos_api::maps::CreateMapRequest;
///
/// let request: CreateMapRequest = serde_json::from_str(r#"{"name":"Novo mapa","folder_id":null}"#)?;
/// assert!(request.folder_id.is_none());
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateMapRequest {
    /// Nome do mapa novo.
    pub name: MapName,
    /// Onde ele nasce; `None` = raiz.
    pub folder_id: Option<FolderId>,
}

/// Resposta do `POST /maps` e do `GET /maps/{id}`: o resumo e o documento.
///
/// # Examples
///
/// ```
/// use daidalos_api::maps::MapResponse;
///
/// assert!(serde_json::from_str::<MapResponse>("{}").is_err());
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapResponse {
    /// O mapa como a lista o mostra.
    pub summary: MapSummary,
    /// O documento inteiro.
    pub document: MapDocument,
}

/// Corpo do `PATCH /maps/{id}`: o nome novo e a versão que o app viu (versão
/// velha responde `409`).
///
/// # Examples
///
/// ```
/// use daidalos_api::maps::RenameMapRequest;
///
/// assert!(serde_json::from_str::<RenameMapRequest>(r#"{"doc_version":1,"name":""}"#).is_err());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenameMapRequest {
    /// A versão do documento que o app tem.
    pub doc_version: u64,
    /// O nome novo.
    pub name: MapName,
}

/// Corpo do `PUT /maps/{id}/folder`.
///
/// # Examples
///
/// ```
/// use daidalos_api::maps::MoveMapRequest;
///
/// let to_root: MoveMapRequest = serde_json::from_str(r#"{"folder_id":null}"#)?;
/// assert!(to_root.folder_id.is_none());
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoveMapRequest {
    /// O destino; `None` = raiz.
    pub folder_id: Option<FolderId>,
}

/// Corpo do `PUT /maps/{id}/tags`: o conjunto inteiro de tags do mapa, até
/// [`MAX_TAGS_PER_MAP`] e sem repetidos.
///
/// # Examples
///
/// ```
/// use daidalos_api::library::TagId;
/// use daidalos_api::maps::SetMapTagsRequest;
///
/// let request = SetMapTagsRequest::new(vec![TagId::new("t-1")])?;
/// assert_eq!(request.tag_ids().len(), 1);
/// # Ok::<(), daidalos_api::maps::SetMapTagsRequestError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawSetMapTagsRequest")]
pub struct SetMapTagsRequest {
    tag_ids: Vec<TagId>,
}

impl SetMapTagsRequest {
    /// Confere o limite e os repetidos.
    ///
    /// # Errors
    ///
    /// [`SetMapTagsRequestError`] com mais de 20 ids ou um id repetido.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_api::library::TagId;
    /// use daidalos_api::maps::{SetMapTagsRequest, SetMapTagsRequestError};
    ///
    /// let twice = vec![TagId::new("t-1"), TagId::new("t-1")];
    /// let refused = SetMapTagsRequest::new(twice);
    /// assert_eq!(refused, Err(SetMapTagsRequestError::Repeated { id: TagId::new("t-1") }));
    /// ```
    pub fn new(tag_ids: Vec<TagId>) -> Result<Self, SetMapTagsRequestError> {
        if tag_ids.len() > MAX_TAGS_PER_MAP {
            return Err(SetMapTagsRequestError::TooMany {
                count: tag_ids.len(),
            });
        }
        if let Some(id) = first_repeated(&tag_ids) {
            return Err(SetMapTagsRequestError::Repeated { id: id.clone() });
        }
        Ok(Self { tag_ids })
    }

    /// Os ids, na ordem recebida.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_api::maps::SetMapTagsRequest;
    ///
    /// assert!(SetMapTagsRequest::new(Vec::new())?.tag_ids().is_empty());
    /// # Ok::<(), daidalos_api::maps::SetMapTagsRequestError>(())
    /// ```
    #[must_use]
    pub fn tag_ids(&self) -> &[TagId] {
        &self.tag_ids
    }
}

fn first_repeated(tag_ids: &[TagId]) -> Option<&TagId> {
    let mut seen = HashSet::new();
    tag_ids.iter().find(|id| !seen.insert(*id))
}

/// A forma crua do JSON, antes do limite e dos repetidos.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSetMapTagsRequest {
    tag_ids: Vec<TagId>,
}

impl TryFrom<RawSetMapTagsRequest> for SetMapTagsRequest {
    type Error = SetMapTagsRequestError;

    fn try_from(raw: RawSetMapTagsRequest) -> Result<Self, Self::Error> {
        Self::new(raw.tag_ids)
    }
}

/// Por que um [`SetMapTagsRequest`] foi recusado.
///
/// # Examples
///
/// ```
/// use daidalos_api::maps::SetMapTagsRequestError;
///
/// let message = SetMapTagsRequestError::TooMany { count: 21 }.to_string();
/// assert_eq!(message, "a map can have at most 20 tags, got 21");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetMapTagsRequestError {
    /// Mais ids que o limite.
    TooMany {
        /// Quantos ids chegaram.
        count: usize,
    },
    /// O mesmo id duas vezes.
    Repeated {
        /// O primeiro id que se repetiu.
        id: TagId,
    },
}

impl fmt::Display for SetMapTagsRequestError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooMany { count } => write!(
                formatter,
                "a map can have at most {MAX_TAGS_PER_MAP} tags, got {count}"
            ),
            Self::Repeated { id } => write!(formatter, "tag_ids must not repeat, got {id} twice"),
        }
    }
}

impl std::error::Error for SetMapTagsRequestError {}

#[cfg(test)]
mod tests {
    use daidalos_core::document::DocumentName;

    use super::*;

    fn summary() -> MapSummary {
        let document = MapDocument::new(DocumentName::new("Cripta").unwrap());
        MapSummary {
            id: MapId::new("m-1"),
            name: document.name().clone(),
            folder_id: None,
            doc_version: 3,
            created_at: UnixMillis::new(10),
            updated_at: UnixMillis::new(20),
            tags: Vec::new(),
            preview: MapPreview::of(&document),
        }
    }

    fn tag_ids_json(ids: &[String]) -> String {
        let quoted: Vec<String> = ids.iter().map(|id| format!(r#""{id}""#)).collect();
        format!(r#"{{"tag_ids":[{}]}}"#, quoted.join(","))
    }

    #[test]
    fn rename_with_empty_name_is_refused_in_json() {
        let refused = serde_json::from_str::<RenameMapRequest>(r#"{"doc_version":1,"name":""}"#);
        let message = refused.unwrap_err().to_string();
        assert!(message.contains("got 0"), "{message}");
    }

    #[test]
    fn set_tags_with_21_ids_is_refused_citing_the_count() {
        let ids: Vec<String> = (0..21).map(|index| format!("t-{index}")).collect();
        let refused = serde_json::from_str::<SetMapTagsRequest>(&tag_ids_json(&ids));
        let message = refused.unwrap_err().to_string();
        assert!(message.contains("at most 20 tags, got 21"), "{message}");
    }

    #[test]
    fn set_tags_with_20_ids_is_accepted() {
        let ids: Vec<String> = (0..20).map(|index| format!("t-{index}")).collect();
        let request: SetMapTagsRequest = serde_json::from_str(&tag_ids_json(&ids)).unwrap();
        assert_eq!(request.tag_ids().len(), 20);
    }

    #[test]
    fn set_tags_with_a_repeated_id_is_refused_citing_it() {
        let ids = ["t-1", "t-2", "t-1"].map(String::from);
        let refused = serde_json::from_str::<SetMapTagsRequest>(&tag_ids_json(&ids));
        let message = refused.unwrap_err().to_string();
        assert!(message.contains("got t-1 twice"), "{message}");
    }

    #[test]
    fn map_summary_round_trips_and_refuses_an_extra_field() {
        let json = serde_json::to_string(&summary()).unwrap();
        assert_eq!(
            serde_json::from_str::<MapSummary>(&json).unwrap(),
            summary()
        );
        let extra = json.replacen('{', r#"{"thumbnail_url":"x","#, 1);
        let message = serde_json::from_str::<MapSummary>(&extra)
            .unwrap_err()
            .to_string();
        assert!(
            message.contains("unknown field `thumbnail_url`"),
            "{message}"
        );
    }

    #[test]
    fn map_summary_dates_are_bare_millis() {
        let json = serde_json::to_string(&summary()).unwrap();
        assert!(
            json.contains(r#""created_at":10,"updated_at":20"#),
            "{json}"
        );
    }
}
