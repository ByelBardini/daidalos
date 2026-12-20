use std::sync::Arc;

use daidalos_api::folders::UpdateFolderRequest;
use daidalos_api::library::{FolderId, MapId, UnixMillis};
use daidalos_api::maps::{
    MapListQuery, MapScope, MapSort, MoveMapRequest, RenameMapRequest, SaveMapDocumentRequest,
    SetMapTagsRequest,
};
use daidalos_api::tags::RenameTagRequest;
use daidalos_api::trash::{RestoredTo, TrashKind};
use daidalos_core::library::{FolderName, MapName, TagName};

use super::super::fixtures::{START, ScratchDir, new_folder, new_map, new_tag};
use super::super::{LocalDatabase, library_path};
use super::LocalLibraryRepository;
use crate::services::{LibraryFailure, LibraryRepository};
use crate::test_support::{FixedWallClock, SequentialIdSource};

const DAY: i64 = 86_400_000;

struct Port {
    repository: Arc<dyn LibraryRepository>,
}

async fn port() -> Port {
    let repository = LocalLibraryRepository::new(
        LocalDatabase::in_memory().await.unwrap(),
        Arc::new(SequentialIdSource::default()),
        Arc::new(FixedWallClock::at(UnixMillis::new(START))),
    );
    Port {
        repository: Arc::new(repository),
    }
}

impl Port {
    async fn map(&self, name: &str, folder: Option<&FolderId>) -> MapId {
        let request = new_map(name, folder);
        let created = self.repository.create_map(&request).await;
        created.unwrap().id
    }

    async fn folder(&self, name: &str, parent: Option<&FolderId>) -> FolderId {
        let request = new_folder(name, parent);
        let created = self.repository.create_folder(&request).await;
        created.unwrap().id
    }

    async fn names_in(&self, scope: MapScope) -> Vec<String> {
        let query = MapListQuery {
            scope,
            sort: MapSort::Name,
        };
        let listed = self.repository.list_maps(&query).await;
        let maps = listed.unwrap().maps;
        maps.iter()
            .map(|map| map.name.as_str().to_owned())
            .collect()
    }

    async fn trashed(&self) -> Vec<String> {
        let listed = self.repository.list_trash().await.unwrap();
        listed.items.into_iter().map(|item| item.name).collect()
    }
}

#[tokio::test]
async fn a_map_created_in_a_folder_is_listed_there_and_counted() {
    let port = port().await;
    let cellar = port.folder("Porões", None).await;

    port.map("Adega", Some(&cellar)).await;

    let in_folder = port.names_in(MapScope::Folder(Some(cellar))).await;
    assert_eq!(in_folder, ["Adega"]);
    let tree = port.repository.list_folders().await.unwrap();
    assert_eq!(tree.folders.len(), 1);
    assert_eq!(tree.folders[0].map_count, 1);
}

#[tokio::test]
async fn saved_renamed_and_moved_map_is_read_back_through_the_port() {
    let port = port().await;
    let cellar = port.folder("Porões", None).await;
    let id = port.map("Adega", None).await;
    let Port { repository } = &port;

    let opened = repository.get_map(&id).await.unwrap();
    let save = SaveMapDocumentRequest::new(1, opened.document);
    let saved = repository.save_map_document(&id, &save).await;
    assert_eq!(saved.unwrap().doc_version, 2);
    let rename = RenameMapRequest {
        doc_version: 2,
        name: MapName::new("Cripta").unwrap(),
    };
    repository.rename_map(&id, &rename).await.unwrap();
    let destination = MoveMapRequest {
        folder_id: Some(cellar.clone()),
    };
    repository.move_map(&id, &destination).await.unwrap();

    let summary = repository.get_map(&id).await.unwrap().summary;
    assert_eq!(summary.name.as_str(), "Cripta");
    assert_eq!(summary.doc_version, 3);
    assert_eq!(summary.folder_id, Some(cellar));
}

#[tokio::test]
async fn duplicated_map_goes_to_the_trash_and_comes_back() {
    let port = port().await;
    let id = port.map("Adega", None).await;
    let Port { repository } = &port;

    let copy = repository.duplicate_map(&id).await.unwrap().id;
    repository.trash_map(&copy).await.unwrap();
    assert_eq!(port.names_in(MapScope::Folder(None)).await, ["Adega"]);
    assert_eq!(port.trashed().await.len(), 1);
    let restored = repository.restore(TrashKind::Map, copy.as_str()).await;

    assert_eq!(restored.unwrap().restored_to, RestoredTo::Original);
    assert_eq!(port.names_in(MapScope::Folder(None)).await.len(), 2);
}

#[tokio::test]
async fn updated_and_trashed_folder_is_purged_for_good() {
    let port = port().await;
    let id = port.folder("Porões", None).await;
    let Port { repository } = &port;
    let name = Some(FolderName::new("Masmorras").unwrap());
    let request = UpdateFolderRequest::new(name, None).unwrap();

    let updated = repository.update_folder(&id, &request).await;
    assert_eq!(updated.unwrap().name.as_str(), "Masmorras");
    repository.trash_folder(&id).await.unwrap();
    assert_eq!(port.trashed().await, ["Masmorras"]);
    let purged = repository.purge(TrashKind::Folder, id.as_str()).await;

    purged.unwrap();
    assert_eq!(port.trashed().await.len(), 0);
}

#[tokio::test]
async fn emptying_the_trash_leaves_it_with_nothing_to_restore() {
    let port = port().await;
    let id = port.map("Adega", None).await;
    let Port { repository } = &port;
    repository.trash_map(&id).await.unwrap();

    repository.empty_trash().await.unwrap();

    assert_eq!(port.trashed().await.len(), 0);
    let restored = repository.restore(TrashKind::Map, id.as_str()).await;
    assert_eq!(restored, Err(LibraryFailure::NotFound));
}

#[tokio::test]
async fn tagged_map_is_found_by_the_tag_and_loses_it_when_deleted() {
    let port = port().await;
    let id = port.map("Adega", None).await;
    port.map("Torre", None).await;
    let Port { repository } = &port;
    let tag = repository.create_tag(&new_tag("boss")).await;
    let tag = tag.unwrap().id;
    let tags = SetMapTagsRequest::new(vec![tag.clone()]).unwrap();

    repository.set_map_tags(&id, &tags).await.unwrap();
    let rename = RenameTagRequest {
        name: TagName::new("chefe").unwrap(),
    };
    repository.rename_tag(&tag, &rename).await.unwrap();

    assert_eq!(port.names_in(MapScope::Tag(tag.clone())).await, ["Adega"]);
    let listed = repository.list_tags().await.unwrap().tags;
    assert_eq!((listed[0].name.as_str(), listed[0].map_count), ("chefe", 1));
    repository.delete_tag(&tag).await.unwrap();
    assert_eq!(repository.list_tags().await.unwrap().tags.len(), 0);
    let summary = repository.get_map(&id).await.unwrap().summary;
    assert_eq!(summary.tags.len(), 0);
}

#[tokio::test]
async fn restoring_an_unknown_id_is_not_found() {
    let port = port().await;

    let restored = port.repository.restore(TrashKind::Folder, "nothing").await;

    assert_eq!(restored, Err(LibraryFailure::NotFound));
}

#[tokio::test]
async fn library_opened_under_a_data_dir_keeps_its_maps_between_runs() {
    let scratch = ScratchDir::new("repository-reopen");
    let ids = Arc::new(SequentialIdSource::default());
    let clock = Arc::new(FixedWallClock::at(UnixMillis::new(START)));
    let first = LocalLibraryRepository::open_under(scratch.path(), ids.clone(), clock.clone());
    let first = first.await.unwrap();
    let created = first.create_map(&new_map("Adega", None)).await;
    let id = created.unwrap().id;
    first.maps.database.close().await;

    let again = LocalLibraryRepository::open_under(scratch.path(), ids, clock).await;

    let again = again.unwrap();
    let kept = again.get_map(&id).await.unwrap();
    assert_eq!(kept.summary.name.as_str(), "Adega");
    assert!(library_path(scratch.path()).is_file());
    again.maps.database.close().await;
}

#[tokio::test]
async fn purge_expired_removes_what_passed_thirty_days_in_the_trash() {
    let clock = Arc::new(FixedWallClock::at(UnixMillis::new(START)));
    let library = LocalLibraryRepository::new(
        LocalDatabase::in_memory().await.unwrap(),
        Arc::new(SequentialIdSource::default()),
        clock,
    );
    let created = library.create_map(&new_map("Adega", None)).await;
    library.trash_map(&created.unwrap().id).await.unwrap();

    let report = library
        .purge_expired(UnixMillis::new(START + 30 * DAY))
        .await;

    assert_eq!(report.unwrap().maps, 1);
    assert_eq!(library.list_trash().await.unwrap().items.len(), 0);
}

async fn file_port(path: &std::path::Path) -> Arc<dyn LibraryRepository> {
    Arc::new(LocalLibraryRepository::new(
        LocalDatabase::open(path).await.unwrap(),
        Arc::new(SequentialIdSource::default()),
        Arc::new(FixedWallClock::at(UnixMillis::new(START))),
    ))
}

#[tokio::test]
async fn the_change_stamp_moves_only_when_another_connection_writes() {
    let scratch = ScratchDir::new("stamp");
    let path = library_path(scratch.path());
    let app = file_port(&path).await;
    let outside = file_port(&path).await;

    let start = app.change_stamp().await.unwrap();
    app.create_map(&new_map("Adega", None)).await.unwrap();
    let after_own = app.change_stamp().await.unwrap();
    outside.create_tag(&new_tag("Porões")).await.unwrap();
    let after_outside = app.change_stamp().await.unwrap();

    assert_eq!(after_own, start);
    assert_ne!(after_outside, start);
}
