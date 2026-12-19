//! Fakes nomeados das portas do app (`services`).

mod scripted_library;

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use daidalos_api::library::UnixMillis;
use daidalos_core::document::{LayerId, ShapeId};

use crate::i18n::relative_time::UtcOffset;
use crate::services::{
    IdSource, LibraryFailure, LibraryFuture, LibraryOpener, LibraryRepository, WallClock,
};

pub(crate) use scripted_library::{LibraryCall, ScriptedLibraryRepository};

/// [`LibraryOpener`] de respostas em fila; fila vazia responde `Storage`.
#[derive(Default)]
pub(crate) struct ScriptedLibraryOpener {
    answers: Mutex<VecDeque<Result<Arc<dyn LibraryRepository>, LibraryFailure>>>,
}

impl ScriptedLibraryOpener {
    pub(crate) fn opening(self, library: Arc<dyn LibraryRepository>) -> Self {
        lock(&self.answers).push_back(Ok(library));
        self
    }

    pub(crate) fn failing(self) -> Self {
        lock(&self.answers).push_back(Err(LibraryFailure::Storage));
        self
    }
}

impl LibraryOpener for ScriptedLibraryOpener {
    fn open(&self) -> LibraryFuture<'_, Arc<dyn LibraryRepository>> {
        let answer = lock(&self.answers)
            .pop_front()
            .unwrap_or(Err(LibraryFailure::Storage));
        Box::pin(async move { answer })
    }
}

/// Relógio parado num instante, em UTC salvo `in_offset`; `advance` anda
/// para frente sem dormir.
#[derive(Debug)]
pub(crate) struct FixedWallClock {
    now: Mutex<UnixMillis>,
    offset: UtcOffset,
}

impl FixedWallClock {
    pub(crate) fn at(now: UnixMillis) -> Self {
        Self {
            now: Mutex::new(now),
            offset: UtcOffset::UTC,
        }
    }

    pub(crate) fn in_offset(self, offset: UtcOffset) -> Self {
        Self { offset, ..self }
    }

    pub(crate) fn advance(&self, millis: i64) {
        let mut now = lock(&self.now);
        *now = UnixMillis::new(now.get() + millis);
    }
}

impl WallClock for FixedWallClock {
    fn now(&self) -> UnixMillis {
        *lock(&self.now)
    }

    fn offset(&self) -> UtcOffset {
        self.offset
    }
}

/// [`IdSource`] previsível: camadas e formas dividem um contador, então
/// `layer_id`, `shape_id`, `layer_id` dão `…0001`, `…0002`, `…0003`.
#[derive(Debug, Default)]
pub(crate) struct SequentialIdSource {
    issued: AtomicU64,
}

impl SequentialIdSource {
    fn next_uuid(&self) -> uuid::Uuid {
        let issued = self.issued.fetch_add(1, Ordering::Relaxed);
        uuid::Uuid::from_u128(u128::from(issued) + 1)
    }
}

impl IdSource for SequentialIdSource {
    fn layer_id(&self) -> LayerId {
        LayerId::from_uuid(self.next_uuid())
    }

    fn shape_id(&self) -> ShapeId {
        ShapeId::from_uuid(self.next_uuid())
    }

    fn wall_id(&self) -> daidalos_core::document::WallId {
        daidalos_core::document::WallId::from_uuid(self.next_uuid())
    }

    fn opening_id(&self) -> daidalos_core::document::OpeningId {
        daidalos_core::document::OpeningId::from_uuid(self.next_uuid())
    }

    fn light_id(&self) -> daidalos_core::document::LightId {
        daidalos_core::document::LightId::from_uuid(self.next_uuid())
    }

    fn area_id(&self) -> daidalos_core::document::AreaId {
        daidalos_core::document::AreaId::from_uuid(self.next_uuid())
    }

    fn object_id(&self) -> daidalos_core::document::ObjectId {
        daidalos_core::document::ObjectId::from_uuid(self.next_uuid())
    }

    fn note_id(&self) -> daidalos_core::document::NoteId {
        daidalos_core::document::NoteId::from_uuid(self.next_uuid())
    }

    fn group_id(&self) -> daidalos_core::document::GroupId {
        daidalos_core::document::GroupId::from_uuid(self.next_uuid())
    }

    fn map_id(&self) -> daidalos_api::library::MapId {
        daidalos_api::library::MapId::new(self.next_uuid().to_string())
    }

    fn folder_id(&self) -> daidalos_api::library::FolderId {
        daidalos_api::library::FolderId::new(self.next_uuid().to_string())
    }

    fn tag_id(&self) -> daidalos_api::library::TagId {
        daidalos_api::library::TagId::new(self.next_uuid().to_string())
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use daidalos_api::library::MapId;
    use daidalos_api::maps::SaveMapDocumentRequest;
    use daidalos_core::document::{DocumentName, MapDocument};

    use super::*;

    #[test]
    fn fixed_clock_stays_until_advanced() {
        let clock = FixedWallClock::at(UnixMillis::new(1_000));
        assert_eq!(clock.now(), UnixMillis::new(1_000));
        clock.advance(86_400_000);
        assert_eq!(clock.now(), UnixMillis::new(86_401_000));
    }

    #[test]
    fn fixed_clock_is_utc_until_given_an_offset() {
        let brasilia = UtcOffset::from_minutes(-180).unwrap();
        assert_eq!(
            FixedWallClock::at(UnixMillis::new(0)).offset(),
            UtcOffset::UTC
        );
        let clock = FixedWallClock::at(UnixMillis::new(0)).in_offset(brasilia);
        assert_eq!(clock.offset(), brasilia);
    }

    #[test]
    fn sequential_ids_count_up_across_layers_and_shapes() {
        let ids = SequentialIdSource::default();
        let first = ids.layer_id().to_string();
        let second = ids.shape_id().to_string();
        let third = ids.layer_id().to_string();
        assert_eq!(first, "00000000-0000-0000-0000-000000000001");
        assert_eq!(second, "00000000-0000-0000-0000-000000000002");
        assert_eq!(third, "00000000-0000-0000-0000-000000000003");
    }

    #[tokio::test]
    async fn scripted_library_records_the_saved_doc_version() {
        let name = DocumentName::new("Cripta").unwrap();
        let request = SaveMapDocumentRequest::new(3, MapDocument::new(name));
        let repository = ScriptedLibraryRepository::default()
            .with_save_map_document(Err(LibraryFailure::VersionConflict));
        let id = MapId::new("m1");
        let answer = repository.save_map_document(&id, &request).await;
        assert_eq!(answer.unwrap_err(), LibraryFailure::VersionConflict);
        assert_eq!(
            repository.calls(),
            vec![LibraryCall::SaveMapDocument(id, 3)]
        );
    }
}
