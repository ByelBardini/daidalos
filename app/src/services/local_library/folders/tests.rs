use daidalos_api::folders::{FolderListResponse, FolderSummary, UpdateFolderRequest};
use daidalos_api::library::FolderId;
use daidalos_core::library::FolderName;

use super::*;
use crate::services::local_library::fixtures::{Library, START, library, new_folder, new_map};

async fn folder(library: &Library, name: &str, parent: Option<&FolderId>) -> FolderId {
    let created = library.folders.create(&new_folder(name, parent)).await;
    created.unwrap().id
}

/// Uma pasta dentro da outra, `levels` vezes; devolve os ids de cima para baixo.
async fn chain(library: &Library, levels: usize) -> Vec<FolderId> {
    let mut ids: Vec<FolderId> = Vec::new();
    for level in 1..=levels {
        let id = folder(library, &format!("Nível {level}"), ids.last()).await;
        ids.push(id);
    }
    ids
}

fn move_into(target: Option<&FolderId>) -> UpdateFolderRequest {
    UpdateFolderRequest::new(None, Some(target.cloned())).unwrap()
}

fn counts(list: &FolderListResponse, id: &FolderId) -> (u32, u32) {
    let found: &FolderSummary = list.folders.iter().find(|entry| entry.id == *id).unwrap();
    (found.map_count, found.folder_count)
}

#[tokio::test]
async fn an_empty_library_has_no_folders_and_no_root_maps() {
    let library = library().await;

    let list = library.folders.list().await.unwrap();

    assert_eq!(list.folders, []);
    assert_eq!(list.root_map_count, 0);
}

#[tokio::test]
async fn counts_cover_only_live_direct_children() {
    let library = library().await;
    let ids = chain(&library, 3).await;
    let discarded = folder(&library, "Apagada", Some(&ids[0])).await;
    library.folders.trash(&discarded).await.unwrap();
    for (name, place) in [("Raiz", None), ("A", Some(&ids[0])), ("B", Some(&ids[1]))] {
        library.maps.create(&new_map(name, place)).await.unwrap();
    }
    let gone = library
        .maps
        .create(&new_map("Fora", Some(&ids[0])))
        .await
        .unwrap();
    library.maps.trash(&gone.id).await.unwrap();

    let list = library.folders.list().await.unwrap();

    assert_eq!(list.root_map_count, 1);
    assert_eq!(counts(&list, &ids[0]), (1, 1));
    assert_eq!(counts(&list, &ids[1]), (1, 1));
    assert_eq!(counts(&list, &ids[2]), (0, 0));
    assert_eq!(list.folders.len(), 3);
}

#[tokio::test]
async fn folders_are_listed_oldest_first() {
    let library = library().await;
    library.clock.advance(100);
    let later = folder(&library, "Depois", None).await;
    library.clock.advance(-50);
    let earlier = folder(&library, "Antes", None).await;

    let list = library.folders.list().await.unwrap();

    let ids: Vec<FolderId> = list.folders.into_iter().map(|entry| entry.id).collect();
    assert_eq!(ids, [earlier, later]);
}

#[tokio::test]
async fn the_sixteenth_level_is_accepted_and_the_seventeenth_is_too_deep() {
    let library = library().await;
    let ids = chain(&library, 16).await;

    let refused = library
        .folders
        .create(&new_folder("Nível 17", ids.last()))
        .await;

    assert_eq!(refused.unwrap_err(), LibraryFailure::FolderTooDeep);
    assert_eq!(library.folders.list().await.unwrap().folders.len(), 16);
}

#[tokio::test]
async fn creating_under_a_folder_that_is_not_live_is_not_found() {
    let library = library().await;
    let gone = folder(&library, "Apagada", None).await;
    library.folders.trash(&gone).await.unwrap();

    let created = library
        .folders
        .create(&new_folder("Filha", Some(&gone)))
        .await;

    assert_eq!(created.unwrap_err(), LibraryFailure::NotFound);
}

#[tokio::test]
async fn renaming_keeps_the_place_and_the_counts() {
    let library = library().await;
    let ids = chain(&library, 2).await;
    let name = FolderName::new("Ravenloft").unwrap();
    let request = UpdateFolderRequest::new(Some(name.clone()), None).unwrap();

    let renamed = library.folders.update(&ids[1], &request).await.unwrap();

    let list = library.folders.list().await.unwrap();
    assert_eq!(renamed.name, name);
    assert_eq!(renamed.parent_id, Some(ids[0].clone()));
    assert_eq!(list.folders[1], renamed);
}

#[tokio::test]
async fn moving_to_the_root_detaches_from_the_parent() {
    let library = library().await;
    let ids = chain(&library, 2).await;

    let moved = library.folders.update(&ids[1], &move_into(None)).await;

    assert_eq!(moved.unwrap().parent_id, None);
    let list = library.folders.list().await.unwrap();
    assert_eq!(counts(&list, &ids[0]), (0, 0));
}

#[tokio::test]
async fn moving_a_folder_inside_itself_is_refused() {
    let library = library().await;
    let ids = chain(&library, 3).await;

    for target in [&ids[0], &ids[2]] {
        let refused = library
            .folders
            .update(&ids[0], &move_into(Some(target)))
            .await;

        assert_eq!(
            refused.unwrap_err(),
            LibraryFailure::FolderIntoItself,
            "{target}"
        );
    }
}

#[tokio::test]
async fn moving_a_subtree_past_sixteen_levels_is_too_deep() {
    let library = library().await;
    let deep = chain(&library, 15).await;
    let pair = chain(&library, 2).await;

    let refused = library
        .folders
        .update(&pair[0], &move_into(deep.last()))
        .await;

    assert_eq!(refused.unwrap_err(), LibraryFailure::FolderTooDeep);
}

#[tokio::test]
async fn updating_or_trashing_an_unknown_folder_is_not_found() {
    let library = library().await;
    let nobody = FolderId::new("nenhuma");

    let updated = library.folders.update(&nobody, &move_into(None)).await;
    let trashed = library.folders.trash(&nobody).await;

    assert_eq!(updated.unwrap_err(), LibraryFailure::NotFound);
    assert_eq!(trashed.unwrap_err(), LibraryFailure::NotFound);
}

type Mark = (String, Option<i64>, Option<String>);

async fn marks(library: &Library, statement: &'static str) -> Vec<Mark> {
    sqlx::query_as(statement)
        .fetch_all(library.database.pool())
        .await
        .unwrap()
}

#[tokio::test]
async fn trashing_a_folder_takes_descendants_and_maps_under_its_root() {
    let library = library().await;
    let ids = chain(&library, 3).await;
    for (name, place) in [
        ("Fundo", Some(&ids[2])),
        ("Meio", Some(&ids[1])),
        ("Solto", None),
    ] {
        library.maps.create(&new_map(name, place)).await.unwrap();
    }
    library.clock.advance(500);

    library.folders.trash(&ids[1]).await.unwrap();

    let at = Some(START + 500);
    let root = Some(ids[1].to_string());
    let folders = marks(
        &library,
        "SELECT name, deleted_at, trash_root_id FROM folders ORDER BY name",
    )
    .await;
    let maps = marks(
        &library,
        "SELECT name, deleted_at, trash_root_id FROM maps ORDER BY name",
    )
    .await;
    assert_eq!(
        folders,
        [
            ("Nível 1".to_owned(), None, None),
            ("Nível 2".to_owned(), at, None),
            ("Nível 3".to_owned(), at, root.clone()),
        ]
    );
    assert_eq!(
        maps,
        [
            ("Fundo".to_owned(), at, root.clone()),
            ("Meio".to_owned(), at, root),
            ("Solto".to_owned(), None, None),
        ]
    );
}

#[tokio::test]
async fn trashing_the_parent_keeps_what_was_trashed_before_on_its_own() {
    let library = library().await;
    let ids = chain(&library, 2).await;
    library.folders.trash(&ids[1]).await.unwrap();
    library.clock.advance(500);

    library.folders.trash(&ids[0]).await.unwrap();

    let folders = marks(
        &library,
        "SELECT name, deleted_at, trash_root_id FROM folders ORDER BY name",
    )
    .await;
    assert_eq!(
        folders,
        [
            ("Nível 1".to_owned(), Some(START + 500), None),
            ("Nível 2".to_owned(), Some(START), None),
        ]
    );
}
