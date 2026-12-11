use daidalos_api::library::{FolderId, MapId, UnixMillis};
use daidalos_api::maps::{MoveMapRequest, SetMapTagsRequest};
use daidalos_api::trash::{RestoredTo, TrashContents, TrashItem, TrashKind};

use super::*;
use crate::services::local_library::fixtures::{
    Library, START, library, new_folder, new_map, new_tag,
};

const DAY: i64 = 86_400_000;

async fn folder(library: &Library, name: &str, parent: Option<&FolderId>) -> FolderId {
    library
        .folders
        .create(&new_folder(name, parent))
        .await
        .unwrap()
        .id
}

async fn map(library: &Library, name: &str, place: Option<&FolderId>) -> MapId {
    library.maps.create(&new_map(name, place)).await.unwrap().id
}

async fn items(library: &Library) -> Vec<TrashItem> {
    library.trash.list().await.unwrap().items
}

async fn trashed_names(library: &Library) -> Vec<String> {
    items(library)
        .await
        .into_iter()
        .map(|item| item.name)
        .collect()
}

async fn rows(library: &Library, table: &str) -> i64 {
    let statement = match table {
        "maps" => "SELECT count(*) FROM maps",
        _ => "SELECT count(*) FROM folders",
    };
    sqlx::query_scalar(statement)
        .fetch_one(library.database.pool())
        .await
        .unwrap()
}

async fn place_of(library: &Library, id: &MapId) -> Option<FolderId> {
    library.maps.open(id).await.unwrap().summary.folder_id
}

/// `Campanha > Ato > Cena`, com um mapa em cada nível.
async fn campaign(library: &Library) -> (FolderId, FolderId, MapId) {
    let top = folder(library, "Campanha", None).await;
    let act = folder(library, "Ato", Some(&top)).await;
    let scene = folder(library, "Cena", Some(&act)).await;
    map(library, "Mapa 1", Some(&top)).await;
    map(library, "Mapa 2", Some(&act)).await;
    let deep = map(library, "Mapa 3", Some(&scene)).await;
    (top, act, deep)
}

#[tokio::test]
async fn a_trashed_map_and_folder_are_listed_with_purge_date_origin_and_contents() {
    let library = library().await;
    let (top, act, _) = campaign(&library).await;
    let loose = map(&library, "Solto", Some(&top)).await;
    library.maps.trash(&loose).await.unwrap();
    library.clock.advance(DAY);
    library.folders.trash(&act).await.unwrap();

    let listed = items(&library).await;

    assert_eq!(listed.len(), 2);
    let (folder, map) = (&listed[0], &listed[1]);
    assert_eq!(
        (folder.kind, folder.name.as_str()),
        (TrashKind::Folder, "Ato")
    );
    assert_eq!(
        folder.contents,
        Some(TrashContents {
            maps: 2,
            folders: 1
        })
    );
    assert_eq!(folder.origin.as_deref(), Some("Campanha"));
    assert_eq!(folder.preview, None);
    assert_eq!(folder.deleted_at, UnixMillis::new(START + DAY));
    assert_eq!(folder.purge_at, UnixMillis::new(START + 31 * DAY));
    assert_eq!((map.kind, map.name.as_str()), (TrashKind::Map, "Solto"));
    assert!(map.preview.is_some());
    assert_eq!(map.contents, None);
}

#[tokio::test]
async fn restoring_a_map_with_a_live_origin_returns_it_there() {
    let library = library().await;
    let place = folder(&library, "Pasta", None).await;
    let id = map(&library, "Mapa", Some(&place)).await;
    library.maps.trash(&id).await.unwrap();

    let restored = library
        .trash
        .restore(TrashKind::Map, id.as_str())
        .await
        .unwrap();

    assert_eq!(restored.restored_to, RestoredTo::Original);
    assert_eq!(place_of(&library, &id).await, Some(place));
    assert_eq!(items(&library).await, []);
}

#[tokio::test]
async fn restoring_a_map_whose_origin_is_trashed_sends_it_to_the_root() {
    let library = library().await;
    let place = folder(&library, "Pasta", None).await;
    let id = map(&library, "Mapa", Some(&place)).await;
    library.maps.trash(&id).await.unwrap();
    library.folders.trash(&place).await.unwrap();

    let restored = library
        .trash
        .restore(TrashKind::Map, id.as_str())
        .await
        .unwrap();

    assert_eq!(restored.restored_to, RestoredTo::Root);
    assert_eq!(place_of(&library, &id).await, None);
}

#[tokio::test]
async fn restoring_a_folder_brings_back_what_it_carried_in_the_same_hierarchy() {
    let library = library().await;
    let (top, _, deep) = campaign(&library).await;
    library.folders.trash(&top).await.unwrap();

    let restored = library
        .trash
        .restore(TrashKind::Folder, top.as_str())
        .await
        .unwrap();

    assert_eq!(restored.restored_to, RestoredTo::Original);
    let live = library.folders.list().await.unwrap().folders;
    assert_eq!(live.len(), 3);
    assert!(place_of(&library, &deep).await.is_some());
}

#[tokio::test]
async fn restoring_what_is_not_a_trash_item_of_its_own_is_not_found() {
    let library = library().await;
    let (top, act, deep) = campaign(&library).await;
    library.folders.trash(&top).await.unwrap();

    let carried_folder = library.trash.restore(TrashKind::Folder, act.as_str()).await;
    let carried_map = library.trash.purge(TrashKind::Map, deep.as_str()).await;
    let wrong_kind = library.trash.restore(TrashKind::Map, top.as_str()).await;

    assert_eq!(carried_folder, Err(LibraryFailure::NotFound));
    assert_eq!(carried_map, Err(LibraryFailure::NotFound));
    assert_eq!(wrong_kind, Err(LibraryFailure::NotFound));
}

#[tokio::test]
async fn purging_a_folder_removes_the_whole_subtree() {
    let library = library().await;
    let (top, _, deep) = campaign(&library).await;
    let tag = library.tags.create(&new_tag("Tag")).await.unwrap().id;
    let request = SetMapTagsRequest::new(vec![tag]).unwrap();
    library.tags.set_map_tags(&deep, &request).await.unwrap();
    library.folders.trash(&top).await.unwrap();

    library
        .trash
        .purge(TrashKind::Folder, top.as_str())
        .await
        .unwrap();

    assert_eq!(rows(&library, "folders").await, 0);
    assert_eq!(rows(&library, "maps").await, 0);
}

#[tokio::test]
async fn purging_a_folder_leaves_items_trashed_before_it_with_the_root_as_origin() {
    let library = library().await;
    let top = folder(&library, "Campanha", None).await;
    let act = folder(&library, "Ato", Some(&top)).await;
    let early = map(&library, "Antes", Some(&act)).await;
    let moved = map(&library, "Movido", None).await;
    let request = MoveMapRequest {
        folder_id: Some(top.clone()),
    };
    library.maps.move_to(&moved, &request).await.unwrap();
    library.maps.trash(&early).await.unwrap();
    library.folders.trash(&act).await.unwrap();
    library.folders.trash(&top).await.unwrap();

    library
        .trash
        .purge(TrashKind::Folder, top.as_str())
        .await
        .unwrap();

    let listed = items(&library).await;
    let mut left: Vec<(&str, Option<&str>)> = listed
        .iter()
        .map(|item| (item.name.as_str(), item.origin.as_deref()))
        .collect();
    left.sort_unstable();
    assert_eq!(left, [("Antes", Some("Ato")), ("Ato", None)]);
}

#[tokio::test]
async fn emptying_removes_every_item_and_keeps_what_is_alive() {
    let library = library().await;
    let (top, _, _) = campaign(&library).await;
    let loose = map(&library, "Solto", None).await;
    map(&library, "Vivo", None).await;
    library.maps.trash(&loose).await.unwrap();
    library.folders.trash(&top).await.unwrap();

    library.trash.empty().await.unwrap();

    assert_eq!(items(&library).await, []);
    assert_eq!(rows(&library, "maps").await, 1);
    assert_eq!(rows(&library, "folders").await, 0);
}

#[tokio::test]
async fn the_purge_keeps_29_days_and_removes_30() {
    let library = library().await;
    let old_map = map(&library, "Velho", None).await;
    let old_folder = folder(&library, "Pasta velha", None).await;
    map(&library, "Dentro", Some(&old_folder)).await;
    let young = map(&library, "Novo", None).await;
    library.maps.trash(&old_map).await.unwrap();
    library.folders.trash(&old_folder).await.unwrap();
    library.clock.advance(DAY);
    library.maps.trash(&young).await.unwrap();

    let early = library
        .trash
        .purge_expired(UnixMillis::new(START + 30 * DAY - 1))
        .await;
    let due = library
        .trash
        .purge_expired(UnixMillis::new(START + 30 * DAY))
        .await;

    assert_eq!(early, Ok(PurgeReport::default()));
    assert_eq!(
        due,
        Ok(PurgeReport {
            maps: 1,
            folders: 1
        })
    );
    assert_eq!(trashed_names(&library).await, ["Novo"]);
    assert_eq!(rows(&library, "maps").await, 1);
}
