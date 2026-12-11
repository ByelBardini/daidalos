use daidalos_api::library::{FolderId, MapId, TagId};
use daidalos_api::maps::{
    MapListQuery, MapScope, MapSort, MoveMapRequest, SearchText, SetMapTagsRequest,
};

use super::*;
use crate::services::local_library::fixtures::{Library, library, new_folder, new_map, new_tag};

async fn map(library: &Library, name: &str, folder: Option<&FolderId>) -> MapId {
    let created = library.maps.create(&new_map(name, folder)).await;
    created.unwrap().id
}

async fn tagged(library: &Library, map: &MapId, name: &str) -> TagId {
    let tag = library.tags.create(&new_tag(name)).await.unwrap().id;
    let request = SetMapTagsRequest::new(vec![tag.clone()]).unwrap();
    library.tags.set_map_tags(map, &request).await.unwrap();
    tag
}

async fn names(library: &Library, scope: MapScope, sort: MapSort) -> Vec<String> {
    let listed = library.maps.list(&MapListQuery { scope, sort }).await;
    let maps = listed.unwrap().maps;
    maps.iter()
        .map(|map| map.name.as_str().to_owned())
        .collect()
}

fn search(text: &str) -> MapScope {
    MapScope::Search(SearchText::new(text).unwrap())
}

#[tokio::test]
async fn a_folder_lists_only_its_live_direct_maps_and_the_root_only_loose_ones() {
    let library = library().await;
    let outer = library
        .folders
        .create(&new_folder("Fora", None))
        .await
        .unwrap()
        .id;
    let inner = library
        .folders
        .create(&new_folder("Dentro", Some(&outer)))
        .await
        .unwrap()
        .id;
    map(&library, "Solto", None).await;
    map(&library, "Na pasta", Some(&outer)).await;
    map(&library, "Na subpasta", Some(&inner)).await;
    let gone = map(&library, "Apagado", Some(&outer)).await;
    library.maps.trash(&gone).await.unwrap();

    let in_outer = names(&library, MapScope::Folder(Some(outer)), MapSort::Name).await;
    let in_root = names(&library, MapScope::Folder(None), MapSort::Name).await;

    assert_eq!(in_outer, ["Na pasta"]);
    assert_eq!(in_root, ["Solto"]);
}

#[tokio::test]
async fn each_sort_orders_the_list_its_own_way() {
    let library = library().await;
    let first = map(&library, "cripta", None).await;
    library.clock.advance(10);
    map(&library, "Árvore", None).await;
    library.clock.advance(10);
    map(&library, "Bosque", None).await;
    library.clock.advance(10);
    let request = MoveMapRequest { folder_id: None };
    library.maps.move_to(&first, &request).await.unwrap();
    let root = || MapScope::Folder(None);

    let by_name = names(&library, root(), MapSort::Name).await;
    let by_edit = names(&library, root(), MapSort::Edited).await;
    let by_creation = names(&library, root(), MapSort::Created).await;

    assert_eq!(by_name, ["Árvore", "Bosque", "cripta"]);
    assert_eq!(by_edit, ["cripta", "Bosque", "Árvore"]);
    assert_eq!(by_creation, ["Bosque", "Árvore", "cripta"]);
}

#[tokio::test]
async fn search_matches_part_of_the_map_name_ignoring_case_and_accented_case() {
    let library = library().await;
    map(&library, "Árvore Anciã", None).await;
    map(&library, "Taverna", None).await;

    let found = names(&library, search("ÁRVORE anci"), MapSort::Name).await;

    assert_eq!(found, ["Árvore Anciã"]);
}

#[tokio::test]
async fn search_matches_a_tag_name_across_folders() {
    let library = library().await;
    let folder = library
        .folders
        .create(&new_folder("Pasta", None))
        .await
        .unwrap()
        .id;
    let cave = map(&library, "Caverna", Some(&folder)).await;
    map(&library, "Praia", None).await;
    tagged(&library, &cave, "Subterrâneo").await;

    let found = names(&library, search("TERRÂ"), MapSort::Name).await;

    assert_eq!(found, ["Caverna"]);
}

#[tokio::test]
async fn search_treats_wildcards_as_plain_text() {
    let library = library().await;
    map(&library, "100% chefe", None).await;
    map(&library, "1000 degraus", None).await;

    let found = names(&library, search("100%"), MapSort::Name).await;

    assert_eq!(found, ["100% chefe"]);
}

#[tokio::test]
async fn filtering_by_tag_brings_only_its_maps_with_the_tag_in_the_summary() {
    let library = library().await;
    let cave = map(&library, "Caverna", None).await;
    map(&library, "Praia", None).await;
    let tag = tagged(&library, &cave, "Masmorra").await;

    let query = MapListQuery {
        scope: MapScope::Tag(tag.clone()),
        sort: MapSort::Edited,
    };
    let listed = library.maps.list(&query).await.unwrap();

    assert_eq!(listed.maps.len(), 1);
    assert_eq!(listed.maps[0].id, cave);
    assert_eq!(listed.maps[0].tags[0].id, tag);
}

#[tokio::test]
async fn listing_an_unknown_tag_or_a_trashed_folder_is_not_found() {
    let library = library().await;
    let folder = library
        .folders
        .create(&new_folder("Pasta", None))
        .await
        .unwrap()
        .id;
    library.folders.trash(&folder).await.unwrap();

    for scope in [
        MapScope::Tag(TagId::new("nope")),
        MapScope::Folder(Some(folder)),
    ] {
        let query = MapListQuery {
            scope,
            sort: MapSort::Name,
        };
        let listed = library.maps.list(&query).await;
        assert_eq!(listed, Err(LibraryFailure::NotFound), "{query:?}");
    }
}
