use std::sync::Arc;

use daidalos_core::document::{DocumentName, MapDocument};
use daidalos_core::library::TagName;
use time::OffsetDateTime;
use time::macros::datetime;

use super::*;
use crate::modules::maps::StoredMap;
use crate::test_support::{FakeClock, InMemoryMapRepository, InMemoryTagRepository, SequentialIds};

const NOW: OffsetDateTime = datetime!(2026-12-02 10:00 UTC);
const OWNER: Uuid = Uuid::from_u128(500);
const STRANGER: Uuid = Uuid::from_u128(600);
const TAVERN: Uuid = Uuid::from_u128(900);

struct Fixture {
    service: TagsService,
    tags: Arc<InMemoryTagRepository>,
}

fn fixture() -> Fixture {
    let tags = Arc::new(InMemoryTagRepository::default());
    let maps = Arc::new(InMemoryMapRepository::default());
    maps.seed(tavern());
    tags.add_map(OWNER, TAVERN, true);
    let clock = Arc::new(FakeClock::new(NOW));
    let maps_service = MapsService::new(maps, Arc::new(SequentialIds::default()), clock.clone());
    let service = TagsService::new(
        tags.clone(),
        Arc::new(maps_service),
        Arc::new(SequentialIds::default()),
        clock,
    );
    Fixture { service, tags }
}

fn tavern() -> StoredMap {
    StoredMap {
        id: TAVERN,
        owner_id: OWNER,
        folder_id: None,
        document: MapDocument::new(DocumentName::new("Taverna").unwrap()),
        doc_version: 3,
        created_at: OffsetDateTime::UNIX_EPOCH,
        updated_at: OffsetDateTime::UNIX_EPOCH,
        tags: Vec::new(),
    }
}

fn named(name: &str) -> CreateTagRequest {
    CreateTagRequest {
        name: TagName::new(name).unwrap(),
    }
}

fn rename_to(name: &str) -> RenameTagRequest {
    RenameTagRequest {
        name: TagName::new(name).unwrap(),
    }
}

fn set_of(ids: &[&TagId]) -> SetMapTagsRequest {
    SetMapTagsRequest::new(ids.iter().map(|id| (*id).clone()).collect()).unwrap()
}

fn tavern_id() -> MapId {
    MapId::new(TAVERN.to_string())
}

impl Fixture {
    async fn create(&self, owner: Uuid, name: &str) -> TagId {
        self.service.create(owner, &named(name)).await.unwrap().id
    }
}

#[tokio::test]
async fn same_name_in_another_case_is_exists() {
    let fixture = fixture();
    fixture.create(OWNER, "masmorra").await;

    let refused = fixture.service.create(OWNER, &named("Masmorra")).await;

    assert!(
        matches!(refused, Err(TagsError::Exists { .. })),
        "{refused:?}"
    );
}

#[tokio::test]
async fn another_owner_may_use_the_same_name() {
    let fixture = fixture();
    fixture.create(OWNER, "masmorra").await;

    let created = fixture.service.create(STRANGER, &named("masmorra")).await;

    assert!(created.is_ok(), "{created:?}");
}

#[tokio::test]
async fn list_is_by_lower_name_with_zero_maps() {
    let fixture = fixture();
    fixture.create(OWNER, "masmorra").await;
    fixture.create(OWNER, "Cidade").await;

    let listed = fixture.service.list(OWNER).await.unwrap().tags;

    let names: Vec<&str> = listed.iter().map(|tag| tag.name.as_str()).collect();
    assert_eq!(names, ["Cidade", "masmorra"]);
    assert!(listed.iter().all(|tag| tag.map_count == 0));
}

#[tokio::test]
async fn renaming_into_another_tags_name_is_exists() {
    let fixture = fixture();
    fixture.create(OWNER, "masmorra").await;
    let city = fixture.create(OWNER, "cidade").await;

    let refused = fixture
        .service
        .rename(OWNER, &city, &rename_to("Masmorra"))
        .await;

    assert!(
        matches!(refused, Err(TagsError::Exists { .. })),
        "{refused:?}"
    );
}

#[tokio::test]
async fn changing_only_the_case_of_its_own_name_passes() {
    let fixture = fixture();
    let dungeon = fixture.create(OWNER, "masmorra").await;

    let renamed = fixture
        .service
        .rename(OWNER, &dungeon, &rename_to("Masmorra"))
        .await
        .unwrap();

    assert_eq!(renamed.name.as_str(), "Masmorra");
}

#[tokio::test]
async fn stranger_cannot_rename_or_delete() {
    let fixture = fixture();
    let dungeon = fixture.create(OWNER, "masmorra").await;

    let renamed = fixture
        .service
        .rename(STRANGER, &dungeon, &rename_to("x"))
        .await;
    let deleted = fixture.service.delete(STRANGER, &dungeon).await;

    assert!(
        matches!(renamed, Err(TagsError::NotFound { .. })),
        "{renamed:?}"
    );
    assert!(
        matches!(deleted, Err(TagsError::NotFound { .. })),
        "{deleted:?}"
    );
}

#[tokio::test]
async fn set_map_tags_replaces_the_links_and_touches_the_map() {
    let fixture = fixture();
    let dungeon = fixture.create(OWNER, "masmorra").await;
    let city = fixture.create(OWNER, "cidade").await;
    let id = tavern_id();
    fixture
        .service
        .set_map_tags(OWNER, &id, &set_of(&[&dungeon, &city]))
        .await
        .unwrap();

    let summary = fixture
        .service
        .set_map_tags(OWNER, &id, &set_of(&[&city]))
        .await
        .unwrap();

    let city_uuid = Uuid::parse_str(city.as_str()).unwrap();
    assert_eq!(fixture.tags.links(), [(TAVERN, city_uuid)]);
    assert_eq!(fixture.tags.touched().last(), Some(&(TAVERN, NOW)));
    assert_eq!(summary.doc_version, 3);
}

#[tokio::test]
async fn a_stranger_tag_is_not_found_and_nothing_changes() {
    let fixture = fixture();
    let foreign = fixture.create(STRANGER, "masmorra").await;

    let refused = fixture
        .service
        .set_map_tags(OWNER, &tavern_id(), &set_of(&[&foreign]))
        .await;

    assert!(
        matches!(refused, Err(TagsError::NotFound { kind: "tag", .. })),
        "{refused:?}"
    );
    assert_eq!(fixture.tags.links(), []);
}

#[tokio::test]
async fn a_stranger_map_or_a_bad_id_is_not_found() {
    let fixture = fixture();
    let foreign = fixture.create(STRANGER, "masmorra").await;

    let stranger = fixture
        .service
        .set_map_tags(STRANGER, &tavern_id(), &set_of(&[&foreign]))
        .await;
    let bad = fixture
        .service
        .set_map_tags(OWNER, &MapId::new("taverna"), &set_of(&[]))
        .await;

    assert!(
        matches!(stranger, Err(TagsError::NotFound { kind: "map", .. })),
        "{stranger:?}"
    );
    assert!(
        matches!(bad, Err(TagsError::NotFound { kind: "map", .. })),
        "{bad:?}"
    );
}

#[tokio::test]
async fn delete_takes_the_tag_off_the_maps() {
    let fixture = fixture();
    let dungeon = fixture.create(OWNER, "masmorra").await;
    fixture
        .service
        .set_map_tags(OWNER, &tavern_id(), &set_of(&[&dungeon]))
        .await
        .unwrap();

    fixture.service.delete(OWNER, &dungeon).await.unwrap();

    assert_eq!(fixture.tags.links(), []);
    assert_eq!(fixture.service.list(OWNER).await.unwrap().tags, []);
}
