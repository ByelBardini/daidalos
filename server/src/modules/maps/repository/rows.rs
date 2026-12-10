//! A conversão entre o [`StoredMap`] e as colunas do Postgres: a linha lida
//! (documento em texto, tags em dois arrays) e as colunas gravadas.

use daidalos_core::document::MapDocument;
use daidalos_core::library::TagName;
use sqlx::FromRow;
use time::OffsetDateTime;
use uuid::Uuid;

use super::MapRepositoryError;
use crate::modules::maps::domain::{MapTag, StoredMap};

/// As colunas que o banco guarda no formato dele.
pub(super) struct WrittenMap {
    pub(super) document: String,
    pub(super) schema_version: i32,
    pub(super) doc_version: i64,
}

impl WrittenMap {
    pub(super) fn of(map: &StoredMap) -> Result<Self, MapRepositoryError> {
        let document =
            serde_json::to_string(&map.document).map_err(|error| corrupt(map.id, &error))?;
        let schema = map.document.schema_version().get();
        let schema_version = i32::try_from(schema).map_err(|_| MapRepositoryError::CorruptRow {
            id: map.id,
            reason: format!("schema_version must fit in integer, got {schema}"),
        })?;
        Ok(Self {
            document,
            schema_version,
            doc_version: written_version(map.id, map.doc_version)?,
        })
    }
}

/// A versão como `bigint`.
pub(super) fn written_version(id: Uuid, version: u64) -> Result<i64, MapRepositoryError> {
    i64::try_from(version).map_err(|_| MapRepositoryError::CorruptRow {
        id,
        reason: format!("doc_version must fit in bigint, got {version}"),
    })
}

fn corrupt(id: Uuid, error: &impl std::fmt::Display) -> MapRepositoryError {
    MapRepositoryError::CorruptRow {
        id,
        reason: error.to_string(),
    }
}

/// A linha do `SELECT_LIVE`.
#[derive(FromRow)]
pub(super) struct MapRow {
    id: Uuid,
    owner_id: Uuid,
    folder_id: Option<Uuid>,
    document: String,
    doc_version: i64,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
    tag_ids: Vec<Uuid>,
    tag_names: Vec<String>,
}

impl MapRow {
    /// O mapa com o documento lido (e migrado) pelo core.
    pub(super) fn into_map(self) -> Result<StoredMap, MapRepositoryError> {
        Ok(StoredMap {
            document: document_of(self.id, &self.document)?,
            doc_version: version_of(self.id, self.doc_version)?,
            tags: tags_of(self.id, self.tag_ids, self.tag_names)?,
            id: self.id,
            owner_id: self.owner_id,
            folder_id: self.folder_id,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }
}

fn document_of(id: Uuid, text: &str) -> Result<MapDocument, MapRepositoryError> {
    serde_json::from_str(text).map_err(|error| MapRepositoryError::CorruptRow {
        id,
        reason: format!("document must be a MapDocument, got: {error}"),
    })
}

fn version_of(id: Uuid, value: i64) -> Result<u64, MapRepositoryError> {
    u64::try_from(value).map_err(|_| MapRepositoryError::CorruptRow {
        id,
        reason: format!("doc_version must be >= 1, got {value}"),
    })
}

fn tags_of(
    map: Uuid,
    ids: Vec<Uuid>,
    names: Vec<String>,
) -> Result<Vec<MapTag>, MapRepositoryError> {
    ids.into_iter()
        .zip(names)
        .map(|(id, name)| {
            let name = TagName::new(&name).map_err(|error| corrupt(map, &error))?;
            Ok(MapTag { id, name })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(document: &str) -> MapRow {
        MapRow {
            id: Uuid::from_u128(3),
            owner_id: Uuid::from_u128(9),
            folder_id: None,
            document: document.to_owned(),
            doc_version: 2,
            created_at: OffsetDateTime::UNIX_EPOCH,
            updated_at: OffsetDateTime::UNIX_EPOCH,
            tag_ids: vec![Uuid::from_u128(7)],
            tag_names: vec!["Cidade".to_owned()],
        }
    }

    #[test]
    fn unreadable_document_is_corrupt_citing_the_map() {
        let error = row(r#"{"name":"Sem versão"}"#).into_map().unwrap_err();

        let message = error.to_string();
        assert!(
            message.contains(&Uuid::from_u128(3).to_string()),
            "{message}"
        );
        assert!(message.contains("must be a MapDocument"), "{message}");
    }

    #[test]
    fn schema_1_row_is_written_back_as_schema_8_with_next_version_and_tags() {
        let document = r##"{"schema_version":1,"name":"Taverna","grid":{"color":"#000000","opacity":0.25,"thickness":0.02,"style":"line","visible":true},"background":"#d9cfb8"}"##;
        let migrated = r##"{"schema_version":8,"name":"Taverna","grid":{"color":"#000000","opacity":0.25,"thickness":0.02,"style":"line","visible":true},"background":"#d9cfb8","lighting":{"enabled":false,"ambient":{"color":"#1b2440","darkness":0.7}},"layers":[{"id":"00000000-0000-7000-8000-000000000001","name":"Chão","visible":true,"locked":false,"opacity":1.0,"content":{"kind":"floor","shapes":[]}}]}"##;
        let map = row(document).into_map().unwrap();

        let written = WrittenMap::of(&map).unwrap();

        assert_eq!(written.document, migrated);
        assert_eq!((written.schema_version, written.doc_version), (8, 2));
        assert_eq!(map.tags[0].name.as_str(), "Cidade");
    }
}
