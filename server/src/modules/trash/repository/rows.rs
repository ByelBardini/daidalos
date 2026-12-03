//! A linha do `LIST` e a conversão para o [`TrashEntry`].

use daidalos_api::maps::MapPreview;
use daidalos_api::trash::{TrashContents, TrashKind};
use daidalos_core::document::MapDocument;
use sqlx::FromRow;
use time::OffsetDateTime;
use uuid::Uuid;

use super::TrashRepositoryError;
use crate::modules::trash::domain::TrashEntry;

/// Uma linha do `LIST`: pasta (`document` nulo) ou mapa (contagens zero).
#[derive(FromRow)]
pub(super) struct TrashRow {
    kind: String,
    id: Uuid,
    name: String,
    origin: Option<String>,
    deleted_at: OffsetDateTime,
    document: Option<String>,
    map_count: i64,
    folder_count: i64,
}

impl TrashRow {
    /// O item: o mapa com a miniatura do documento, a pasta com o que levou.
    pub(super) fn into_entry(self) -> Result<TrashEntry, TrashRepositoryError> {
        let (kind, preview, contents) = match self.kind.as_str() {
            "map" => (TrashKind::Map, Some(self.preview()?), None),
            "folder" => (TrashKind::Folder, None, Some(self.contents()?)),
            other => {
                let reason = format!("kind must be map or folder, got {other:?}");
                return Err(corrupt(self.id, reason));
            }
        };
        Ok(TrashEntry {
            kind,
            id: self.id,
            name: self.name,
            origin: self.origin,
            deleted_at: self.deleted_at,
            preview,
            contents,
        })
    }

    fn preview(&self) -> Result<MapPreview, TrashRepositoryError> {
        let text = self.document.as_deref().unwrap_or_default();
        let document: MapDocument = serde_json::from_str(text).map_err(|error| {
            corrupt(
                self.id,
                format!("document must be a MapDocument, got: {error}"),
            )
        })?;
        Ok(MapPreview::of(&document))
    }

    fn contents(&self) -> Result<TrashContents, TrashRepositoryError> {
        Ok(TrashContents {
            maps: count(self.id, self.map_count)?,
            folders: count(self.id, self.folder_count)?,
        })
    }
}

fn count(id: Uuid, value: i64) -> Result<u32, TrashRepositoryError> {
    u32::try_from(value)
        .map_err(|_| corrupt(id, format!("count must be 0..=u32::MAX, got {value}")))
}

const fn corrupt(id: Uuid, reason: String) -> TrashRepositoryError {
    TrashRepositoryError::CorruptRow { id, reason }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOCUMENT: &str = r##"{"schema_version":1,"name":"Taverna","grid":{"color":"#000000","opacity":0.25,"thickness":0.02,"style":"line","visible":true},"background":"#d9cfb8"}"##;

    fn row(kind: &str, document: Option<&str>) -> TrashRow {
        TrashRow {
            kind: kind.to_owned(),
            id: Uuid::from_u128(3),
            name: "Taverna".to_owned(),
            origin: Some("Barovia".to_owned()),
            deleted_at: OffsetDateTime::UNIX_EPOCH,
            document: document.map(str::to_owned),
            map_count: 2,
            folder_count: 1,
        }
    }

    #[test]
    fn map_row_carries_preview_and_no_contents() {
        let entry = row("map", Some(DOCUMENT)).into_entry().unwrap();

        assert_eq!(entry.kind, TrashKind::Map);
        assert!(entry.preview.is_some());
        assert_eq!(entry.contents, None);
    }

    #[test]
    fn folder_row_carries_contents_and_no_preview() {
        let entry = row("folder", None).into_entry().unwrap();

        let contents = TrashContents {
            maps: 2,
            folders: 1,
        };
        assert_eq!(entry.contents, Some(contents));
        assert_eq!(entry.preview, None);
    }

    #[test]
    fn unreadable_document_is_corrupt_citing_the_map() {
        let error = row("map", Some("{}")).into_entry().unwrap_err();

        let message = error.to_string();
        assert!(
            message.contains(&Uuid::from_u128(3).to_string()),
            "{message}"
        );
        assert!(message.contains("must be a MapDocument"), "{message}");
    }
}
