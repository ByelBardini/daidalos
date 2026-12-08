use std::sync::Arc;

use daidalos_api::library::TagId;
use daidalos_core::document::{DocumentName, MapDocument, SchemaVersion};
use daidalos_core::library::{MapName, TagName};
use time::OffsetDateTime;
use time::macros::datetime;

use super::*;
use crate::modules::maps::{ListFilter, MapRepository, MapRepositoryFuture, MapTag};
use crate::test_support::{FakeClock, InMemoryMapRepository, SequentialIds};

const NOW: OffsetDateTime = datetime!(2026-12-02 10:00 UTC);
const OWNER: Uuid = Uuid::from_u128(500);
const STRANGER: Uuid = Uuid::from_u128(600);
const TAVERN: Uuid = Uuid::from_u128(900);

struct Fixture {
    service: MapsService,
    repository: Arc<InMemoryMapRepository>,
}

fn fixture() -> Fixture {
    let repository = Arc::new(InMemoryMapRepository::default());
    let service = MapsService::new(
        repository.clone(),
        Arc::new(SequentialIds::default()),
        Arc::new(FakeClock::new(NOW)),
    );
    Fixture {
        service,
        repository,
    }
}

fn city_tag() -> MapTag {
    MapTag {
        id: Uuid::from_u128(70),
        name: TagName::new("Cidade").unwrap(),
    }
}

fn tavern(version: u64) -> StoredMap {
    StoredMap {
        id: TAVERN,
        owner_id: OWNER,
        folder_id: None,
        document: MapDocument::new(DocumentName::new("Taverna").unwrap()),
        doc_version: version,
        created_at: OffsetDateTime::UNIX_EPOCH,
        updated_at: OffsetDateTime::UNIX_EPOCH,
        tags: vec![city_tag()],
    }
}

fn tavern_id() -> MapId {
    MapId::new(TAVERN.to_string())
}

fn rename_to(name: &str, version: u64) -> RenameMapRequest {
    RenameMapRequest {
        doc_version: version,
        name: MapName::new(name).unwrap(),
    }
}

impl Fixture {
    fn with_tavern(version: u64) -> Self {
        let fixture = fixture();
        fixture.repository.add_tag(OWNER, city_tag());
        fixture.repository.seed(tavern(version));
        fixture
    }

    fn stored(&self, id: Uuid) -> StoredMap {
        let rows = self.repository.stored();
        let found = rows.iter().find(|row| row.map.id == id);
        found.map(|row| row.map.clone()).unwrap()
    }
}

#[tokio::test]
async fn rename_with_the_current_version_bumps_it_and_renames_the_document() {
    let fixture = Fixture::with_tavern(3);

    let summary = fixture
        .service
        .rename(OWNER, &tavern_id(), &rename_to("Estalagem", 3))
        .await
        .unwrap();

    assert_eq!(summary.doc_version, 4);
    let stored = fixture.stored(TAVERN);
    assert_eq!(stored.doc_version, 4);
    assert_eq!(stored.document.name().as_str(), "Estalagem");
    assert_eq!(stored.updated_at, NOW);
}

#[tokio::test]
async fn rename_with_an_old_version_is_a_conflict_and_saves_nothing() {
    let fixture = Fixture::with_tavern(3);

    let refused = fixture
        .service
        .rename(OWNER, &tavern_id(), &rename_to("Estalagem", 2))
        .await
        .unwrap_err();

    assert!(
        matches!(
            refused,
            MapsError::DocVersionConflict {
                current: 3,
                got: 2,
                ..
            }
        ),
        "{refused:?}"
    );
    assert_eq!(fixture.stored(TAVERN), tavern(3));
}

#[tokio::test]
async fn rename_of_another_owner_map_is_not_found() {
    let fixture = Fixture::with_tavern(1);

    let refused = fixture
        .service
        .rename(STRANGER, &tavern_id(), &rename_to("Minha", 1))
        .await
        .unwrap_err();

    assert!(
        matches!(refused, MapsError::NotFound { kind: "map", .. }),
        "{refused:?}"
    );
    assert_eq!(fixture.stored(TAVERN), tavern(1));
}

#[tokio::test]
async fn duplicate_copies_name_tags_and_restarts_the_version() {
    let fixture = Fixture::with_tavern(5);

    let copy = fixture
        .service
        .duplicate(OWNER, &tavern_id())
        .await
        .unwrap();

    assert_eq!(copy.name.as_str(), "Taverna (cópia)");
    assert_eq!(copy.doc_version, 1);
    assert_eq!(copy.tags.len(), 1);
    assert_eq!(copy.tags[0].id, TagId::new(city_tag().id.to_string()));
    let stored = fixture.stored(Uuid::parse_str(copy.id.as_str()).unwrap());
    assert_eq!(stored.document.name().as_str(), "Taverna (cópia)");
    assert_eq!(stored.tags, vec![city_tag()]);
}

#[tokio::test]
async fn create_in_a_trashed_folder_is_not_found_and_saves_nothing() {
    let fixture = fixture();
    let trashed = Uuid::from_u128(40);
    fixture.repository.add_folder(OWNER, trashed, false);
    let request = CreateMapRequest {
        name: MapName::new("Cripta").unwrap(),
        folder_id: Some(FolderId::new(trashed.to_string())),
    };

    let refused = fixture.service.create(OWNER, &request).await.unwrap_err();

    assert!(
        matches!(refused, MapsError::NotFound { kind: "folder", .. }),
        "{refused:?}"
    );
    assert_eq!(fixture.repository.stored(), Vec::new());
}

#[tokio::test]
async fn create_starts_at_schema_1_and_version_1() {
    let fixture = fixture();
    let request = CreateMapRequest {
        name: MapName::new("Cripta").unwrap(),
        folder_id: None,
    };

    let created = fixture.service.create(OWNER, &request).await.unwrap();

    assert_eq!(created.doc_version, 1);
    let stored = fixture.stored(Uuid::parse_str(created.id.as_str()).unwrap());
    assert_eq!(stored.document.schema_version(), SchemaVersion::CURRENT);
    assert_eq!(SchemaVersion::CURRENT.get(), 6);
    assert_eq!(stored.created_at, NOW);
}

#[tokio::test]
async fn move_keeps_the_version_and_stamps_updated_at() {
    let fixture = Fixture::with_tavern(2);
    let crypt = Uuid::from_u128(41);
    fixture.repository.add_folder(OWNER, crypt, true);
    let request = MoveMapRequest {
        folder_id: Some(FolderId::new(crypt.to_string())),
    };

    let moved = fixture
        .service
        .move_to(OWNER, &tavern_id(), &request)
        .await
        .unwrap();

    assert_eq!(moved.doc_version, 2);
    let stored = fixture.stored(TAVERN);
    assert_eq!(stored.folder_id, Some(crypt));
    assert_eq!(stored.updated_at, NOW);
}

#[tokio::test]
async fn listing_by_another_owner_tag_is_not_found() {
    let fixture = Fixture::with_tavern(1);
    let pairs = [("tag".to_owned(), city_tag().id.to_string())];
    let query = MapListQuery::from_query_pairs(&pairs).unwrap();

    let refused = fixture.service.list(STRANGER, &query).await.unwrap_err();

    assert!(
        matches!(refused, MapsError::NotFound { kind: "tag", .. }),
        "{refused:?}"
    );
}

#[tokio::test]
async fn trashed_map_cannot_be_opened_nor_trashed_again() {
    let fixture = Fixture::with_tavern(1);

    fixture.service.trash(OWNER, &tavern_id()).await.unwrap();

    let open = fixture.service.open(OWNER, &tavern_id()).await.unwrap_err();
    assert!(matches!(open, MapsError::NotFound { .. }), "{open:?}");
    let again = fixture
        .service
        .trash(OWNER, &tavern_id())
        .await
        .unwrap_err();
    assert!(matches!(again, MapsError::NotFound { .. }), "{again:?}");
}

fn crypt_document() -> MapDocument {
    MapDocument::new(DocumentName::new("Cripta — térreo").unwrap())
}

#[tokio::test]
async fn save_document_persists_before_answering_the_new_version() {
    let fixture = Fixture::with_tavern(3);
    let request = SaveMapDocumentRequest::new(3, crypt_document());

    let summary = fixture
        .service
        .save_document(OWNER, &tavern_id(), request)
        .await
        .unwrap();

    assert_eq!(summary.doc_version, 4);
    assert_eq!(summary.name.as_str(), "Cripta — térreo");
    let stored = fixture.stored(TAVERN);
    assert_eq!(stored.document, crypt_document());
    assert_eq!(stored.doc_version, 4);
    assert_eq!(stored.updated_at, NOW);
}

#[tokio::test]
async fn save_document_of_another_owner_map_is_not_found_and_saves_nothing() {
    let fixture = Fixture::with_tavern(1);
    let request = SaveMapDocumentRequest::new(1, crypt_document());

    let refused = fixture
        .service
        .save_document(STRANGER, &tavern_id(), request)
        .await
        .unwrap_err();

    assert!(
        matches!(refused, MapsError::NotFound { kind: "map", .. }),
        "{refused:?}"
    );
    assert_eq!(fixture.stored(TAVERN), tavern(1));
}

fn textured_document() -> MapDocument {
    let texture = r##"{"kind":"texture","texture":{"kind":"builtin","id":"pedra-lisa"},"scale":2.0,"fallback":"#8a8273"}"##;
    let shape = format!(
        r#"{{"id":"00000000-0000-7000-8000-0000000000aa","geometry":{{"kind":"rect","min":[1.0,1.0],"max":[9.0,7.0]}},"fill":{texture},"stroke":{{"paint":{texture},"width":0.1}}}}"#
    );
    let json = format!(
        r##"{{"schema_version":6,"name":"Cripta","grid":{{"color":"#000000","opacity":0.25,"thickness":0.02,"style":"line","visible":true}},"background":"#d9cfb8","layers":[{{"id":"00000000-0000-7000-8000-000000000001","name":"Chão","visible":true,"locked":false,"opacity":1.0,"content":{{"kind":"floor","shapes":[{shape}]}}}}]}}"##
    );
    serde_json::from_str(&json).unwrap()
}

#[tokio::test]
async fn save_document_keeps_the_texture_paint_of_fill_and_stroke() {
    let fixture = Fixture::with_tavern(1);
    let request = SaveMapDocumentRequest::new(1, textured_document());

    fixture
        .service
        .save_document(OWNER, &tavern_id(), request)
        .await
        .unwrap();

    assert_eq!(fixture.stored(TAVERN).document, textured_document());
}

#[tokio::test]
async fn save_textured_document_with_an_old_version_is_a_conflict() {
    let fixture = Fixture::with_tavern(3);
    let request = SaveMapDocumentRequest::new(2, textured_document());

    let refused = fixture
        .service
        .save_document(OWNER, &tavern_id(), request)
        .await
        .unwrap_err();

    assert!(
        matches!(refused, MapsError::DocVersionConflict { .. }),
        "{refused:?}"
    );
    assert_eq!(fixture.stored(TAVERN), tavern(3));
}

/// Deixa outra escrita (o `rival`) passar entre a leitura e o `UPDATE` do serviço.
struct RacingMapRepository {
    inner: InMemoryMapRepository,
    rival: StoredMap,
}

impl MapRepository for RacingMapRepository {
    fn folder_is_live(&self, owner_id: Uuid, folder: Uuid) -> MapRepositoryFuture<'_, bool> {
        self.inner.folder_is_live(owner_id, folder)
    }

    fn tag_exists(&self, owner_id: Uuid, tag: Uuid) -> MapRepositoryFuture<'_, bool> {
        self.inner.tag_exists(owner_id, tag)
    }

    fn list<'a>(
        &'a self,
        owner_id: Uuid,
        filter: &'a ListFilter,
        sort: daidalos_api::maps::MapSort,
    ) -> MapRepositoryFuture<'a, Vec<StoredMap>> {
        self.inner.list(owner_id, filter, sort)
    }

    fn find_live(&self, owner_id: Uuid, id: Uuid) -> MapRepositoryFuture<'_, Option<StoredMap>> {
        self.inner.find_live(owner_id, id)
    }

    fn insert<'a>(&'a self, map: &'a StoredMap) -> MapRepositoryFuture<'a, bool> {
        self.inner.insert(map)
    }

    fn save_versioned<'a>(
        &'a self,
        map: &'a StoredMap,
        expected: u64,
    ) -> MapRepositoryFuture<'a, bool> {
        Box::pin(async move {
            self.inner.save_versioned(&self.rival, expected).await?;
            self.inner.save_versioned(map, expected).await
        })
    }

    fn move_to<'a>(&'a self, moved: &'a StoredMap) -> MapRepositoryFuture<'a, bool> {
        self.inner.move_to(moved)
    }

    fn trash(&self, owner_id: Uuid, id: Uuid, at: OffsetDateTime) -> MapRepositoryFuture<'_, bool> {
        self.inner.trash(owner_id, id, at)
    }
}

/// A taverna na versão 3 e um rival que grava a cripta (versão 4) antes do serviço.
fn racing_service() -> (MapsService, Arc<RacingMapRepository>) {
    let inner = InMemoryMapRepository::default();
    inner.seed(tavern(3));
    let mut rival = tavern(4);
    rival.document = crypt_document();
    let repository = Arc::new(RacingMapRepository { inner, rival });
    let service = MapsService::new(
        repository.clone(),
        Arc::new(SequentialIds::default()),
        Arc::new(FakeClock::new(NOW)),
    );
    (service, repository)
}

#[tokio::test]
async fn save_document_that_loses_the_race_is_a_conflict_and_keeps_the_rival() {
    let (service, repository) = racing_service();
    let mine = MapDocument::new(DocumentName::new("Minha versão").unwrap());

    let refused = service
        .save_document(OWNER, &tavern_id(), SaveMapDocumentRequest::new(3, mine))
        .await
        .unwrap_err();

    assert!(
        matches!(
            refused,
            MapsError::DocVersionConflict {
                current: 4,
                got: 3,
                ..
            }
        ),
        "{refused:?}"
    );
    let stored = repository.inner.stored();
    assert_eq!(stored[0].map.document, crypt_document());
}
