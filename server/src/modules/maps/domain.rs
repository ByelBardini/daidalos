//! Regras dos mapas: os ids da rota, o mapa como o banco o guarda, o resumo da
//! API, o filtro da lista e o resultado do renomear com `doc_version`.

use daidalos_api::library::{FolderId, MapId, TagId, UnixMillis};
use daidalos_api::maps::{
    CreateMapRequest, MapPreview, MapSummary, RenameMapRequest, SearchText, TagRef,
};
use daidalos_core::document::MapDocument;
use daidalos_core::library::{TagName, copy_name};
use time::OffsetDateTime;
use uuid::Uuid;

use super::error::MapsError;

/// Uma tag ligada ao mapa.
///
/// # Examples
///
/// ```
/// use daidalos_core::library::TagName;
/// use daidalos_server::modules::maps::MapTag;
///
/// let tag = MapTag { id: uuid::Uuid::from_u128(7), name: TagName::new("Cripta")? };
/// assert_eq!(tag.name.as_str(), "Cripta");
/// # Ok::<(), daidalos_core::library::TagNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapTag {
    /// Id da tag.
    pub id: Uuid,
    /// Nome da tag.
    pub name: TagName,
}

/// Um mapa vivo como o banco o guarda; o nome é o do documento.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{DocumentName, MapDocument};
/// use daidalos_server::modules::maps::StoredMap;
///
/// let map = StoredMap {
///     id: uuid::Uuid::from_u128(1),
///     owner_id: uuid::Uuid::from_u128(9),
///     folder_id: None,
///     document: MapDocument::new(DocumentName::new("Taverna")?),
///     doc_version: 1,
///     created_at: time::OffsetDateTime::UNIX_EPOCH,
///     updated_at: time::OffsetDateTime::UNIX_EPOCH,
///     tags: Vec::new(),
/// };
/// assert_eq!(map.summary().name.as_str(), "Taverna");
/// # Ok::<(), daidalos_core::document::DocumentNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct StoredMap {
    /// Id do mapa (UUID v7 em produção).
    pub id: Uuid,
    /// O dono da sessão que o criou.
    pub owner_id: Uuid,
    /// A pasta; `None` é a raiz.
    pub folder_id: Option<Uuid>,
    /// O documento, já lido (e migrado) pelo core.
    pub document: MapDocument,
    /// Versão do documento para a concorrência otimista (`>= 1`).
    pub doc_version: u64,
    /// Quando foi criado.
    pub created_at: OffsetDateTime,
    /// Quando foi editado (ou movido) pela última vez.
    pub updated_at: OffsetDateTime,
    /// As tags, por nome sem diferenciar maiúscula.
    pub tags: Vec<MapTag>,
}

impl StoredMap {
    /// Mapa novo na raiz: documento no esquema atual, versão 1, sem tags.
    #[must_use]
    pub fn new(owner_id: Uuid, id: Uuid, request: &CreateMapRequest, at: OffsetDateTime) -> Self {
        Self {
            id,
            owner_id,
            folder_id: None,
            document: MapDocument::new(request.name.clone()),
            doc_version: 1,
            created_at: at,
            updated_at: at,
            tags: Vec::new(),
        }
    }

    /// O mapa como a lista o mostra.
    #[must_use]
    pub fn summary(&self) -> MapSummary {
        MapSummary {
            id: MapId::new(self.id.to_string()),
            name: self.document.name().clone(),
            folder_id: self.folder_id.map(|id| FolderId::new(id.to_string())),
            doc_version: self.doc_version,
            created_at: unix_millis(self.created_at),
            updated_at: unix_millis(self.updated_at),
            tags: self.tags.iter().map(tag_ref).collect(),
            preview: MapPreview::of(&self.document),
        }
    }
}

fn tag_ref(tag: &MapTag) -> TagRef {
    TagRef {
        id: TagId::new(tag.id.to_string()),
        name: tag.name.clone(),
    }
}

/// O instante em milissegundos desde a época, como a API manda.
#[must_use]
pub fn unix_millis(at: OffsetDateTime) -> UnixMillis {
    let millis = at.unix_timestamp_nanos() / 1_000_000;
    // Anos de ±9999 cabem em i64; o teto só existe para não haver pânico.
    let saturated = if millis < 0 { i64::MIN } else { i64::MAX };
    UnixMillis::new(i64::try_from(millis).unwrap_or(saturated))
}

/// De onde vêm os mapas da lista, com os ids já conferidos.
///
/// # Examples
///
/// ```
/// use daidalos_server::modules::maps::ListFilter;
///
/// assert_ne!(ListFilter::Root, ListFilter::Folder(uuid::Uuid::nil()));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListFilter {
    /// Os mapas sem pasta.
    Root,
    /// Os mapas de uma pasta viva do dono (só o nível imediato).
    Folder(Uuid),
    /// Os mapas com uma tag do dono, de qualquer pasta.
    Tag(Uuid),
    /// Nome do mapa ou de tag contendo o texto, sem diferenciar maiúscula.
    Search(SearchText),
}

/// O padrão do `ILIKE` que acha o texto em qualquer posição: `%`, `_` e `\`
/// do texto viram literais.
///
/// # Examples
///
/// ```
/// use daidalos_api::maps::SearchText;
/// use daidalos_server::modules::maps::like_pattern;
///
/// assert_eq!(like_pattern(&SearchText::new("100%")?), r"%100\%%");
/// # Ok::<(), daidalos_api::maps::SearchTextError>(())
/// ```
#[must_use]
pub fn like_pattern(text: &SearchText) -> String {
    let mut pattern = String::from("%");
    for character in text.as_str().chars() {
        if matches!(character, '%' | '_' | '\\') {
            pattern.push('\\');
        }
        pattern.push(character);
    }
    pattern.push('%');
    pattern
}

/// O id da rota como UUID; texto que não é UUID não é mapa de ninguém.
pub(super) fn map_uuid(id: &MapId) -> Result<Uuid, MapsError> {
    parse_uuid("map", id.as_str())
}

/// O id de pasta (da query ou do corpo) como UUID.
pub(super) fn folder_uuid(id: &FolderId) -> Result<Uuid, MapsError> {
    parse_uuid("folder", id.as_str())
}

/// O id de tag da query como UUID.
pub(super) fn tag_uuid(id: &TagId) -> Result<Uuid, MapsError> {
    parse_uuid("tag", id.as_str())
}

fn parse_uuid(kind: &'static str, text: &str) -> Result<Uuid, MapsError> {
    Uuid::parse_str(text).map_err(|_| MapsError::NotFound {
        kind,
        id: text.to_owned(),
    })
}

/// O que um renomear com `doc_version` encontrou.
#[derive(Debug, Clone, PartialEq)]
pub enum RenameOutcome {
    /// A versão bate: o mapa com o nome novo, a versão seguinte e o `updated_at`.
    Renamed(StoredMap),
    /// O mapa existe noutra versão.
    Stale {
        /// A versão que está no banco.
        current: u64,
    },
    /// O mapa não é vivo do dono.
    Missing,
}

/// Aplica o pedido ao mapa encontrado (ou à falta dele).
///
/// # Examples
///
/// ```
/// use daidalos_api::maps::RenameMapRequest;
/// use daidalos_core::library::MapName;
/// use daidalos_server::modules::maps::{RenameOutcome, rename_outcome};
///
/// let request = RenameMapRequest { doc_version: 1, name: MapName::new("Cripta")? };
/// let at = time::OffsetDateTime::UNIX_EPOCH;
/// assert_eq!(rename_outcome(None, &request, at), RenameOutcome::Missing);
/// # Ok::<(), daidalos_core::library::MapNameError>(())
/// ```
#[must_use]
pub fn rename_outcome(
    found: Option<&StoredMap>,
    request: &RenameMapRequest,
    at: OffsetDateTime,
) -> RenameOutcome {
    let Some(map) = found else {
        return RenameOutcome::Missing;
    };
    if map.doc_version != request.doc_version {
        return RenameOutcome::Stale {
            current: map.doc_version,
        };
    }
    let mut renamed = map.clone();
    renamed.document.rename(request.name.clone());
    renamed.doc_version = map.doc_version.saturating_add(1);
    renamed.updated_at = at;
    RenameOutcome::Renamed(renamed)
}

/// A cópia de `source` na mesma pasta: nome de cópia, versão 1, as mesmas tags.
pub(super) fn duplicate_of(source: &StoredMap, id: Uuid, at: OffsetDateTime) -> StoredMap {
    let mut document = source.document.clone();
    document.rename(copy_name(source.document.name()));
    StoredMap {
        id,
        document,
        doc_version: 1,
        created_at: at,
        updated_at: at,
        ..source.clone()
    }
}

#[cfg(test)]
mod tests {
    use daidalos_core::document::DocumentName;
    use daidalos_core::library::MapName;

    use super::*;

    fn tavern(version: u64) -> StoredMap {
        StoredMap {
            id: Uuid::from_u128(1),
            owner_id: Uuid::from_u128(9),
            folder_id: Some(Uuid::from_u128(4)),
            document: MapDocument::new(DocumentName::new("Taverna").unwrap()),
            doc_version: version,
            created_at: OffsetDateTime::UNIX_EPOCH,
            updated_at: OffsetDateTime::UNIX_EPOCH,
            tags: vec![MapTag {
                id: Uuid::from_u128(7),
                name: TagName::new("Cidade").unwrap(),
            }],
        }
    }

    fn rename_to(name: &str, version: u64) -> RenameMapRequest {
        RenameMapRequest {
            doc_version: version,
            name: MapName::new(name).unwrap(),
        }
    }

    fn later() -> OffsetDateTime {
        OffsetDateTime::UNIX_EPOCH + time::Duration::hours(1)
    }

    #[test]
    fn rename_with_the_current_version_bumps_it_and_renames_the_document() {
        let outcome = rename_outcome(Some(&tavern(3)), &rename_to("Estalagem", 3), later());

        let mut expected = tavern(4);
        expected
            .document
            .rename(DocumentName::new("Estalagem").unwrap());
        expected.updated_at = later();
        assert_eq!(outcome, RenameOutcome::Renamed(expected));
    }

    #[test]
    fn rename_with_an_old_version_is_stale_citing_the_current() {
        let outcome = rename_outcome(Some(&tavern(3)), &rename_to("Estalagem", 2), later());

        assert_eq!(outcome, RenameOutcome::Stale { current: 3 });
    }

    #[test]
    fn duplicate_keeps_folder_and_tags_with_a_copy_name_at_version_1() {
        let copy = duplicate_of(&tavern(5), Uuid::from_u128(2), later());

        assert_eq!(copy.document.name().as_str(), "Taverna (cópia)");
        assert_eq!(copy.doc_version, 1);
        assert_eq!(copy.folder_id, Some(Uuid::from_u128(4)));
        assert_eq!(copy.tags, tavern(5).tags);
        assert_eq!(copy.created_at, later());
    }

    #[test]
    fn like_pattern_escapes_wildcards_and_backslash() {
        let text = SearchText::new(r"a_b\c%").unwrap();

        assert_eq!(like_pattern(&text), r"%a\_b\\c\%%");
    }

    #[test]
    fn summary_dates_are_millis_and_ids_are_text() {
        let mut map = tavern(1);
        map.updated_at = OffsetDateTime::UNIX_EPOCH + time::Duration::milliseconds(1_500);

        let summary = map.summary();

        assert_eq!(summary.updated_at, UnixMillis::new(1_500));
        assert_eq!(
            summary.folder_id,
            Some(FolderId::new(Uuid::from_u128(4).to_string()))
        );
        assert_eq!(summary.tags[0].name.as_str(), "Cidade");
    }

    #[test]
    fn route_id_that_is_not_a_uuid_is_not_found() {
        let error = map_uuid(&MapId::new("abc")).unwrap_err();

        assert!(error.to_string().contains("\"abc\""), "{error}");
    }
}
