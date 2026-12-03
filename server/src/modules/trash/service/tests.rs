use std::sync::Arc;

use daidalos_api::trash::RestoredTo;
use daidalos_core::document::{DocumentName, MapDocument};
use time::OffsetDateTime;
use time::macros::datetime;

use super::*;
use crate::modules::trash::{RestoreTarget, TrashRepositoryFuture};
use crate::test_support::{InMemoryTrashRepository, TrashFolderRow, TrashMapRow};

const DELETED: OffsetDateTime = datetime!(2026-12-02 10:00 UTC);
const OWNER: Uuid = Uuid::from_u128(500);
const STRANGER: Uuid = Uuid::from_u128(600);
const FOLDER_A: Uuid = Uuid::from_u128(1);
const FOLDER_B: Uuid = Uuid::from_u128(2);
const MAP_1: Uuid = Uuid::from_u128(11);
const MAP_2: Uuid = Uuid::from_u128(12);

struct Fixture {
    service: TrashService,
    repository: Arc<InMemoryTrashRepository>,
}

fn folder(id: Uuid, parent_id: Option<Uuid>, trash_root_id: Option<Uuid>) -> TrashFolderRow {
    TrashFolderRow {
        id,
        owner_id: OWNER,
        parent_id,
        name: format!("Pasta {}", id.as_u128()),
        deleted_at: Some(DELETED),
        trash_root_id,
    }
}

fn map(id: Uuid, folder_id: Option<Uuid>, trash_root_id: Option<Uuid>) -> TrashMapRow {
    TrashMapRow {
        id,
        owner_id: OWNER,
        folder_id,
        document: MapDocument::new(DocumentName::new("Taverna").unwrap()),
        deleted_at: Some(DELETED),
        trash_root_id,
    }
}

/// A pasta A apagada levou B (dentro dela) e um mapa em cada uma.
fn folder_a_took_b_and_two_maps() -> Fixture {
    let repository = Arc::new(InMemoryTrashRepository::default());
    repository.add_folder(folder(FOLDER_A, None, None));
    repository.add_folder(folder(FOLDER_B, Some(FOLDER_A), Some(FOLDER_A)));
    repository.add_map(map(MAP_1, Some(FOLDER_A), Some(FOLDER_A)));
    repository.add_map(map(MAP_2, Some(FOLDER_B), Some(FOLDER_A)));
    Fixture {
        service: TrashService::new(repository.clone()),
        repository,
    }
}

#[tokio::test]
async fn list_shows_only_the_direct_root_with_what_it_took() {
    let fixture = folder_a_took_b_and_two_maps();

    let listed = fixture.service.list(OWNER).await.unwrap();

    assert_eq!(listed.items.len(), 1);
    let contents = listed.items[0].contents.unwrap();
    assert_eq!((contents.maps, contents.folders), (2, 1));
}

#[tokio::test]
async fn restoring_the_folder_brings_back_all_it_took() {
    let fixture = folder_a_took_b_and_two_maps();

    let restored = fixture
        .service
        .restore(OWNER, TrashKind::Folder, &FOLDER_A.to_string())
        .await
        .unwrap();

    assert_eq!(restored.restored_to, RestoredTo::Original);
    let folders = fixture.repository.folders();
    let maps = fixture.repository.maps();
    let marks: Vec<_> = folders
        .iter()
        .map(|row| (row.deleted_at, row.trash_root_id))
        .chain(maps.iter().map(|row| (row.deleted_at, row.trash_root_id)))
        .collect();
    assert_eq!(marks, vec![(None, None); 4]);
    assert_eq!(folders[1].parent_id, Some(FOLDER_A));
    assert_eq!(maps[1].folder_id, Some(FOLDER_B));
}

#[tokio::test]
async fn restoring_an_orphan_goes_to_root_and_says_so() {
    let fixture = folder_a_took_b_and_two_maps();
    let orphan = Uuid::from_u128(13);
    fixture
        .repository
        .add_map(map(orphan, Some(FOLDER_A), None));

    let restored = fixture
        .service
        .restore(OWNER, TrashKind::Map, &orphan.to_string())
        .await
        .unwrap();

    assert_eq!(restored.restored_to, RestoredTo::Root);
    let back = fixture
        .repository
        .maps()
        .into_iter()
        .find(|row| row.id == orphan);
    assert_eq!(
        back.map(|row| (row.folder_id, row.deleted_at)),
        Some((None, None))
    );
}

#[tokio::test]
async fn restoring_a_carried_item_or_a_strangers_is_not_found() {
    let fixture = folder_a_took_b_and_two_maps();

    let carried = fixture
        .service
        .restore(OWNER, TrashKind::Folder, &FOLDER_B.to_string())
        .await;
    let strangers = fixture
        .service
        .restore(STRANGER, TrashKind::Folder, &FOLDER_A.to_string())
        .await;

    assert!(matches!(carried, Err(TrashError::NotFound { .. })));
    assert!(matches!(strangers, Err(TrashError::NotFound { .. })));
    assert!(fixture.repository.folders()[0].deleted_at.is_some());
}

#[tokio::test]
async fn purging_the_folder_takes_the_subtree() {
    let fixture = folder_a_took_b_and_two_maps();

    fixture
        .service
        .purge(OWNER, TrashKind::Folder, &FOLDER_A.to_string())
        .await
        .unwrap();

    assert_eq!(fixture.repository.folders(), Vec::new());
    assert_eq!(fixture.repository.maps(), Vec::new());
}

#[tokio::test]
async fn purging_a_non_uuid_is_not_found_citing_it() {
    let fixture = folder_a_took_b_and_two_maps();

    let refused = fixture.service.purge(OWNER, TrashKind::Map, "abc").await;

    let error = refused.unwrap_err();
    assert!(
        matches!(&error, TrashError::NotFound { kind: "map", id } if id == "abc"),
        "{error:?}"
    );
}

#[tokio::test]
async fn emptying_leaves_the_strangers_trash() {
    let fixture = folder_a_took_b_and_two_maps();
    let strangers = TrashMapRow {
        owner_id: STRANGER,
        ..map(Uuid::from_u128(99), None, None)
    };
    fixture.repository.add_map(strangers);

    fixture.service.empty(OWNER).await.unwrap();

    assert_eq!(fixture.repository.folders(), Vec::new());
    let left: Vec<Uuid> = fixture.repository.maps().iter().map(|row| row.id).collect();
    assert_eq!(left, vec![Uuid::from_u128(99)]);
}

const PURGE_NOW: OffsetDateTime = datetime!(2027-01-01 00:00 UTC);

fn deleted_at(row: TrashMapRow, at: OffsetDateTime) -> TrashMapRow {
    TrashMapRow {
        deleted_at: Some(at),
        ..row
    }
}

const EXACTLY_THIRTY: Uuid = Uuid::from_u128(21);
const TWENTY_NINE: Uuid = Uuid::from_u128(22);

/// Do dono: um mapa com 30 dias exatos e um com 29. Do estranho: a pasta A, que
/// levou um mapa, com 42 dias.
fn trash_of_two_owners_with_ages() -> Arc<InMemoryTrashRepository> {
    let repository = Arc::new(InMemoryTrashRepository::default());
    let thirty = datetime!(2026-12-02 00:00 UTC);
    let twenty_nine = datetime!(2026-12-03 00:00 UTC);
    let stranger_at = datetime!(2026-11-20 00:00 UTC);
    repository.add_map(deleted_at(map(EXACTLY_THIRTY, None, None), thirty));
    repository.add_map(deleted_at(map(TWENTY_NINE, None, None), twenty_nine));
    repository.add_folder(TrashFolderRow {
        owner_id: STRANGER,
        deleted_at: Some(stranger_at),
        ..folder(FOLDER_A, None, None)
    });
    let carried = map(MAP_1, Some(FOLDER_A), Some(FOLDER_A));
    repository.add_map(TrashMapRow {
        owner_id: STRANGER,
        ..deleted_at(carried, stranger_at)
    });
    repository
}

#[tokio::test]
async fn purge_expired_takes_thirty_days_old_items_of_any_owner() {
    let repository = trash_of_two_owners_with_ages();
    let service = TrashService::new(repository.clone());

    let report = service.purge_expired(PURGE_NOW).await.unwrap();

    assert_eq!(
        report,
        PurgeReport {
            maps: 1,
            folders: 1
        }
    );
    assert_eq!(repository.folders(), Vec::new());
    let left: Vec<Uuid> = repository.maps().iter().map(|row| row.id).collect();
    assert_eq!(left, vec![TWENTY_NINE]);
}

#[tokio::test]
async fn purge_expired_with_nothing_old_reports_nothing() {
    let fixture = folder_a_took_b_and_two_maps();

    let report = fixture.service.purge_expired(DELETED).await.unwrap();

    assert!(report.is_empty(), "{report:?}");
    assert_eq!(fixture.repository.folders().len(), 2);
}

/// A lixeira em memória, mas apagar `broken` falha como o banco falharia.
struct BrokenItemTrashRepository {
    inner: InMemoryTrashRepository,
    broken: Uuid,
}

impl TrashRepository for BrokenItemTrashRepository {
    fn list(&self, owner_id: Uuid) -> TrashRepositoryFuture<'_, Vec<TrashEntry>> {
        self.inner.list(owner_id)
    }

    fn restore(
        &self,
        owner_id: Uuid,
        kind: TrashKind,
        id: Uuid,
    ) -> TrashRepositoryFuture<'_, Option<RestoreTarget>> {
        self.inner.restore(owner_id, kind, id)
    }

    fn purge(&self, owner_id: Uuid, kind: TrashKind, id: Uuid) -> TrashRepositoryFuture<'_, bool> {
        if id == self.broken {
            return Box::pin(async {
                Err(TrashRepositoryError::Database(sqlx::Error::PoolClosed))
            });
        }
        self.inner.purge(owner_id, kind, id)
    }

    fn empty(&self, owner_id: Uuid) -> TrashRepositoryFuture<'_, ()> {
        self.inner.empty(owner_id)
    }

    fn expired_roots(
        &self,
        cutoff: OffsetDateTime,
    ) -> TrashRepositoryFuture<'_, Vec<ExpiredTrashItem>> {
        self.inner.expired_roots(cutoff)
    }
}

#[tokio::test]
async fn a_failing_item_does_not_stop_the_others() {
    let old = datetime!(2026-11-01 00:00 UTC);
    let inner = InMemoryTrashRepository::default();
    inner.add_map(deleted_at(map(MAP_1, None, None), old));
    inner.add_map(deleted_at(map(MAP_2, None, None), old));
    let repository = Arc::new(BrokenItemTrashRepository {
        inner,
        broken: MAP_1,
    });
    let service = TrashService::new(repository.clone());

    let report = service.purge_expired(PURGE_NOW).await.unwrap();

    assert_eq!(
        report,
        PurgeReport {
            maps: 1,
            folders: 0
        }
    );
    let left: Vec<Uuid> = repository.inner.maps().iter().map(|row| row.id).collect();
    assert_eq!(left, vec![MAP_1]);
}
