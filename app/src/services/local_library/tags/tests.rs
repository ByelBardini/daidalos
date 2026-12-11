use daidalos_api::library::{MapId, TagId};
use daidalos_api::maps::{SetMapTagsRequest, SetMapTagsRequestError};
use daidalos_api::tags::RenameTagRequest;
use daidalos_core::library::{MAX_TAGS_PER_MAP, TagName};

use super::*;
use crate::services::local_library::fixtures::{Library, START, library, new_map, new_tag};

async fn tag(library: &Library, name: &str) -> TagId {
    library.tags.create(&new_tag(name)).await.unwrap().id
}

async fn map(library: &Library) -> MapId {
    library
        .maps
        .create(&new_map("Taverna", None))
        .await
        .unwrap()
        .id
}

async fn mark(
    library: &Library,
    map: &MapId,
    tags: &[&TagId],
) -> Result<MapSummary, LibraryFailure> {
    let ids = tags.iter().map(|id| (*id).clone()).collect();
    let request = SetMapTagsRequest::new(ids).unwrap();
    library.tags.set_map_tags(map, &request).await
}

fn renamed(name: &str) -> RenameTagRequest {
    RenameTagRequest {
        name: TagName::new(name).unwrap(),
    }
}

fn names(tags: &[daidalos_api::maps::TagRef]) -> Vec<&str> {
    tags.iter().map(|tag| tag.name.as_str()).collect()
}

#[tokio::test]
async fn tags_are_listed_with_the_count_of_live_maps() {
    let library = library().await;
    let used = tag(&library, "Masmorra").await;
    tag(&library, "Cidade").await;
    let (kept, gone) = (map(&library).await, map(&library).await);
    mark(&library, &kept, &[&used]).await.unwrap();
    mark(&library, &gone, &[&used]).await.unwrap();
    library.maps.trash(&gone).await.unwrap();

    let listed = library.tags.list().await.unwrap();

    let counts: Vec<(&str, u32)> = listed
        .tags
        .iter()
        .map(|tag| (tag.name.as_str(), tag.map_count))
        .collect();
    assert_eq!(counts, [("Cidade", 0), ("Masmorra", 1)]);
}

#[tokio::test]
async fn a_name_that_differs_only_in_case_is_refused_as_existing() {
    let library = library().await;
    tag(&library, "Árvore").await;
    let other = tag(&library, "Cidade").await;

    let created = library.tags.create(&new_tag("ÁRVORE")).await;
    let renaming = library.tags.rename(&other, &renamed("árvore")).await;

    assert_eq!(created, Err(LibraryFailure::TagExists));
    assert_eq!(renaming, Err(LibraryFailure::TagExists));
}

#[tokio::test]
async fn renaming_may_change_only_the_case_and_keeps_the_count() {
    let library = library().await;
    let id = tag(&library, "cidade").await;
    let city = map(&library).await;
    mark(&library, &city, &[&id]).await.unwrap();

    let summary = library.tags.rename(&id, &renamed("Cidade")).await.unwrap();

    assert_eq!(summary.name.as_str(), "Cidade");
    assert_eq!(summary.map_count, 1);
}

#[tokio::test]
async fn deleting_a_tag_takes_it_off_the_maps() {
    let library = library().await;
    let doomed = tag(&library, "Velha").await;
    let kept = tag(&library, "Nova").await;
    let id = map(&library).await;
    mark(&library, &id, &[&doomed, &kept]).await.unwrap();

    library.tags.delete(&doomed).await.unwrap();

    let opened = library.maps.open(&id).await.unwrap();
    assert_eq!(names(&opened.summary.tags), ["Nova"]);
}

#[tokio::test]
async fn an_unknown_tag_cannot_be_renamed_or_deleted() {
    let library = library().await;
    let missing = TagId::new("nope");

    let renaming = library.tags.rename(&missing, &renamed("X")).await;
    let deleting = library.tags.delete(&missing).await;

    assert_eq!(renaming, Err(LibraryFailure::NotFound));
    assert_eq!(deleting, Err(LibraryFailure::NotFound));
}

#[tokio::test]
async fn marking_replaces_the_tags_and_edits_the_map_without_a_new_version() {
    let library = library().await;
    let first = tag(&library, "Um").await;
    let second = tag(&library, "Dois").await;
    let id = map(&library).await;
    mark(&library, &id, &[&first]).await.unwrap();
    library.clock.advance(500);

    let summary = mark(&library, &id, &[&second]).await.unwrap();

    assert_eq!(names(&summary.tags), ["Dois"]);
    assert_eq!(summary.updated_at.get(), START + 500);
    assert_eq!(summary.doc_version, 1);
}

#[tokio::test]
async fn marking_with_an_unknown_tag_or_map_changes_nothing() {
    let library = library().await;
    let known = tag(&library, "Um").await;
    let id = map(&library).await;
    mark(&library, &id, &[&known]).await.unwrap();

    let bad_tag = mark(&library, &id, &[&TagId::new("nope")]).await;
    let bad_map = mark(&library, &MapId::new("nope"), &[&known]).await;

    assert_eq!(bad_tag, Err(LibraryFailure::NotFound));
    assert_eq!(bad_map, Err(LibraryFailure::NotFound));
    let opened = library.maps.open(&id).await.unwrap();
    assert_eq!(names(&opened.summary.tags), ["Um"]);
}

#[tokio::test]
async fn a_map_takes_the_limit_of_tags_and_one_more_cannot_be_asked() {
    let library = library().await;
    let mut ids = Vec::new();
    for number in 0..MAX_TAGS_PER_MAP {
        ids.push(tag(&library, &format!("Tag {number}")).await);
    }
    let id = map(&library).await;

    let summary = mark(&library, &id, &ids.iter().collect::<Vec<_>>())
        .await
        .unwrap();
    ids.push(tag(&library, "Excesso").await);
    let refused = SetMapTagsRequest::new(ids);

    assert_eq!(summary.tags.len(), MAX_TAGS_PER_MAP);
    assert_eq!(
        refused,
        Err(SetMapTagsRequestError::TooMany {
            count: MAX_TAGS_PER_MAP + 1
        })
    );
}
