//! Tipos e regras das tags: a tag do dono, a contagem de mapas vivos, o que uma
//! escrita encontrou no banco e a tradução da colisão de nome sem caixa.

use daidalos_api::library::TagId;
use daidalos_api::tags::TagSummary;
use daidalos_core::library::TagName;
use time::OffsetDateTime;
use uuid::Uuid;

use super::error::TagsError;

/// O índice único `(owner_id, lower(name))`: a violação dele é nome já usado, nunca 500.
pub const UNIQUE_NAME_INDEX: &str = "tags_owner_name_lower_key";

/// Uma tag como o banco a guarda.
///
/// # Examples
///
/// ```
/// use daidalos_core::library::TagName;
/// use daidalos_server::modules::tags::Tag;
///
/// let tag = Tag { id: uuid::Uuid::nil(), owner_id: uuid::Uuid::nil(), name: TagName::new("Cidade")?, created_at: time::OffsetDateTime::UNIX_EPOCH };
/// assert_eq!(tag.name.folded(), "cidade");
/// # Ok::<(), daidalos_core::library::TagNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    /// Id da tag.
    pub id: Uuid,
    /// Dono da tag.
    pub owner_id: Uuid,
    /// Nome como o dono escreveu (a unicidade é pelo `folded`).
    pub name: TagName,
    /// Quando foi criada (pelo `Clock`).
    pub created_at: OffsetDateTime,
}

/// A tag com quantos mapas vivos a usam.
///
/// # Examples
///
/// ```
/// use daidalos_core::library::TagName;
/// use daidalos_server::modules::tags::{Tag, TagEntry};
///
/// let tag = Tag { id: uuid::Uuid::nil(), owner_id: uuid::Uuid::nil(), name: TagName::new("Cidade")?, created_at: time::OffsetDateTime::UNIX_EPOCH };
/// assert_eq!(TagEntry { tag, map_count: 2 }.summary().map_count, 2);
/// # Ok::<(), daidalos_core::library::TagNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagEntry {
    /// A tag.
    pub tag: Tag,
    /// Mapas vivos marcados com ela.
    pub map_count: u32,
}

impl TagEntry {
    /// O resumo da API, com o id em texto.
    #[must_use]
    pub fn summary(&self) -> TagSummary {
        TagSummary {
            id: TagId::new(self.tag.id.to_string()),
            name: self.tag.name.clone(),
            map_count: self.map_count,
        }
    }
}

/// O que gravar o nome de uma tag (criar ou renomear) encontrou.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TagWrite {
    /// Gravou: a tag com a contagem atual.
    Saved(TagEntry),
    /// Outra tag do dono já tem esse nome sem diferenciar maiúscula.
    NameTaken,
    /// A tag não é do dono (só no renomear).
    Missing,
}

/// O conjunto novo de tags de um mapa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapTagsChange {
    /// Dono da sessão.
    pub owner_id: Uuid,
    /// O mapa.
    pub map_id: Uuid,
    /// As tags, sem repetidos.
    pub tag_ids: Vec<Uuid>,
    /// O `updated_at` novo do mapa.
    pub at: OffsetDateTime,
}

/// O que trocar as tags de um mapa encontrou.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapTagsWrite {
    /// Trocou.
    Saved,
    /// O mapa não é vivo do dono.
    MapMissing,
    /// Alguma tag não é do dono.
    TagMissing,
}

/// Se a violação veio do índice do nome sem caixa (a constraint que o Postgres cita).
///
/// # Examples
///
/// ```
/// use daidalos_server::modules::tags::is_name_collision;
///
/// assert!(is_name_collision(Some("tags_owner_name_lower_key")));
/// assert!(!is_name_collision(Some("tags_pkey")));
/// ```
#[must_use]
pub fn is_name_collision(constraint: Option<&str>) -> bool {
    constraint == Some(UNIQUE_NAME_INDEX)
}

/// O resultado de gravar o nome, traduzido: nome usado vira `Exists`, tag sumida vira `NotFound`.
///
/// # Errors
///
/// [`TagsError::Exists`] citando o nome, [`TagsError::NotFound`] citando o id.
///
/// # Examples
///
/// ```
/// use daidalos_core::library::TagName;
/// use daidalos_server::modules::tags::{TagWrite, TagsError, written_entry};
///
/// let name = TagName::new("Masmorra")?;
/// let refused = written_entry(TagWrite::NameTaken, &name, uuid::Uuid::nil());
/// assert!(matches!(refused, Err(TagsError::Exists { .. })));
/// # Ok::<(), daidalos_core::library::TagNameError>(())
/// ```
pub fn written_entry(write: TagWrite, name: &TagName, tag: Uuid) -> Result<TagEntry, TagsError> {
    match write {
        TagWrite::Saved(entry) => Ok(entry),
        TagWrite::NameTaken => Err(TagsError::Exists {
            name: name.as_str().to_owned(),
        }),
        TagWrite::Missing => Err(TagsError::tag_not_found(tag.to_string())),
    }
}

/// O id da tag; o que não é UUID não é tag do dono (404).
///
/// # Errors
///
/// [`TagsError::NotFound`] citando o texto.
///
/// # Examples
///
/// ```
/// use daidalos_api::library::TagId;
/// use daidalos_server::modules::tags::tag_uuid;
///
/// assert!(tag_uuid(&TagId::new("masmorra")).is_err());
/// ```
pub fn tag_uuid(id: &TagId) -> Result<Uuid, TagsError> {
    Uuid::parse_str(id.as_str()).map_err(|_| TagsError::tag_not_found(id.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dungeon() -> Tag {
        Tag {
            id: Uuid::from_u128(1),
            owner_id: Uuid::from_u128(2),
            name: TagName::new("Masmorra").unwrap(),
            created_at: OffsetDateTime::UNIX_EPOCH,
        }
    }

    #[test]
    fn only_the_lower_name_index_is_a_collision() {
        assert!(is_name_collision(Some(UNIQUE_NAME_INDEX)));
        assert!(!is_name_collision(Some("tags_pkey")));
        assert!(!is_name_collision(None));
    }

    #[test]
    fn name_taken_is_exists_citing_the_name() {
        let name = TagName::new("Masmorra").unwrap();

        let error = written_entry(TagWrite::NameTaken, &name, Uuid::nil()).unwrap_err();

        assert!(error.to_string().contains("\"Masmorra\""), "{error}");
    }

    #[test]
    fn missing_is_not_found_and_saved_passes_through() {
        let entry = TagEntry {
            tag: dungeon(),
            map_count: 3,
        };
        let name = entry.tag.name.clone();

        let missing = written_entry(TagWrite::Missing, &name, Uuid::from_u128(1));
        let saved = written_entry(TagWrite::Saved(entry.clone()), &name, Uuid::from_u128(1));

        assert!(matches!(missing, Err(TagsError::NotFound { .. })));
        assert_eq!(saved.unwrap(), entry);
    }

    #[test]
    fn summary_carries_the_id_as_text() {
        let summary = TagEntry {
            tag: dungeon(),
            map_count: 0,
        }
        .summary();

        assert_eq!(summary.id.as_str(), Uuid::from_u128(1).to_string());
        assert_eq!(summary.name.as_str(), "Masmorra");
    }

    #[test]
    fn tag_id_that_is_not_uuid_is_not_found() {
        let error = tag_uuid(&TagId::new("x-1")).unwrap_err();

        assert!(error.to_string().contains("\"x-1\""), "{error}");
    }
}
