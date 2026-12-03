use daidalos_core::library::{FolderName, MapName, TagName};

use super::*;

const REFUSED: Result<(), LibraryFailure> = Err(LibraryFailure::NotFound);

fn token() -> SessionToken {
    SessionToken::new("t")
}

fn root_query() -> MapListQuery {
    MapListQuery {
        scope: daidalos_api::maps::MapScope::Folder(None),
        sort: daidalos_api::maps::MapSort::Edited,
    }
}

fn every_method_refused() -> ScriptedLibraryRepository {
    let failure = LibraryFailure::NotFound;
    ScriptedLibraryRepository::default()
        .with_list_maps(Err(failure))
        .with_create_map(Err(failure))
        .with_get_map(Err(failure))
        .with_rename_map(Err(failure))
        .with_move_map(Err(failure))
        .with_duplicate_map(Err(failure))
        .with_trash_map(REFUSED)
        .with_list_folders(Err(failure))
        .with_create_folder(Err(failure))
        .with_update_folder(Err(failure))
        .with_trash_folder(REFUSED)
        .with_list_tags(Err(failure))
        .with_create_tag(Err(failure))
        .with_rename_tag(Err(failure))
        .with_delete_tag(REFUSED)
        .with_set_map_tags(Err(failure))
        .with_list_trash(Err(failure))
        .with_restore(Err(failure))
        .with_purge(REFUSED)
        .with_empty_trash(REFUSED)
}

struct Requests {
    create_map: CreateMapRequest,
    rename_map: RenameMapRequest,
    move_map: MoveMapRequest,
    create_folder: CreateFolderRequest,
    update_folder: UpdateFolderRequest,
    create_tag: CreateTagRequest,
    rename_tag: RenameTagRequest,
    set_tags: SetMapTagsRequest,
}

fn requests() -> Requests {
    let folder_name = FolderName::new("Ravenloft").unwrap();
    Requests {
        create_map: CreateMapRequest {
            name: MapName::new("Cripta").unwrap(),
            folder_id: None,
        },
        rename_map: RenameMapRequest {
            doc_version: 3,
            name: MapName::new("Cripta II").unwrap(),
        },
        move_map: MoveMapRequest { folder_id: None },
        create_folder: CreateFolderRequest {
            name: folder_name.clone(),
            parent_id: None,
        },
        update_folder: UpdateFolderRequest::new(Some(folder_name), None).unwrap(),
        create_tag: CreateTagRequest {
            name: TagName::new("masmorra").unwrap(),
        },
        rename_tag: RenameTagRequest {
            name: TagName::new("Masmorra").unwrap(),
        },
        set_tags: SetMapTagsRequest::new(vec![TagId::new("t1")]).unwrap(),
    }
}

async fn call_maps(repository: &ScriptedLibraryRepository, requests: &Requests) -> usize {
    let (token, map) = (token(), MapId::new("m1"));
    let answers = [
        repository.list_maps(&token, &root_query()).await.err(),
        repository
            .create_map(&token, &requests.create_map)
            .await
            .err(),
        repository.get_map(&token, &map).await.err(),
        repository
            .rename_map(&token, &map, &requests.rename_map)
            .await
            .err(),
        repository
            .move_map(&token, &map, &requests.move_map)
            .await
            .err(),
        repository.duplicate_map(&token, &map).await.err(),
        repository.trash_map(&token, &map).await.err(),
        repository
            .set_map_tags(&token, &map, &requests.set_tags)
            .await
            .err(),
    ];
    count_refused(&answers)
}

async fn call_folders_and_tags(
    repository: &ScriptedLibraryRepository,
    requests: &Requests,
) -> usize {
    let (token, folder, tag) = (token(), FolderId::new("f1"), TagId::new("t1"));
    let answers = [
        repository.list_folders(&token).await.err(),
        repository
            .create_folder(&token, &requests.create_folder)
            .await
            .err(),
        repository
            .update_folder(&token, &folder, &requests.update_folder)
            .await
            .err(),
        repository.trash_folder(&token, &folder).await.err(),
        repository.list_tags(&token).await.err(),
        repository
            .create_tag(&token, &requests.create_tag)
            .await
            .err(),
        repository
            .rename_tag(&token, &tag, &requests.rename_tag)
            .await
            .err(),
        repository.delete_tag(&token, &tag).await.err(),
    ];
    count_refused(&answers)
}

async fn call_trash(repository: &ScriptedLibraryRepository) -> usize {
    let token = token();
    let answers = [
        repository.list_trash(&token).await.err(),
        repository.restore(&token, TrashKind::Map, "m1").await.err(),
        repository
            .purge(&token, TrashKind::Folder, "f1")
            .await
            .err(),
        repository.empty_trash(&token).await.err(),
    ];
    count_refused(&answers)
}

fn count_refused(answers: &[Option<LibraryFailure>]) -> usize {
    let refused = Some(LibraryFailure::NotFound);
    answers.iter().filter(|answer| **answer == refused).count()
}

#[tokio::test]
async fn each_method_answers_from_its_own_queue_and_is_recorded_in_order() {
    let repository = every_method_refused();
    let requests = requests();
    assert_eq!(call_maps(&repository, &requests).await, 8);
    assert_eq!(call_folders_and_tags(&repository, &requests).await, 8);
    assert_eq!(call_trash(&repository).await, 4);
    let calls = repository.calls();
    assert_eq!(calls.len(), 20);
    assert_eq!(calls[0], LibraryCall::ListMaps(root_query()));
    let rename = LibraryCall::RenameMap(MapId::new("m1"), requests.rename_map);
    assert_eq!(calls[3], rename);
    assert_eq!(calls[17], LibraryCall::Restore(TrashKind::Map, "m1".into()));
    assert_eq!(calls[19], LibraryCall::EmptyTrash);
}

#[tokio::test]
async fn queue_answers_in_order_then_unexpected() {
    let repository = ScriptedLibraryRepository::default()
        .with_trash_map(Ok(()))
        .with_trash_map(Err(LibraryFailure::Offline));
    let (token, map) = (token(), MapId::new("m1"));
    assert_eq!(repository.trash_map(&token, &map).await, Ok(()));
    let second = repository.trash_map(&token, &map).await;
    assert_eq!(second, Err(LibraryFailure::Offline));
    let third = repository.trash_map(&token, &map).await;
    assert_eq!(third, Err(LibraryFailure::Unexpected));
    assert_eq!(repository.calls(), vec![LibraryCall::TrashMap(map); 3]);
}
