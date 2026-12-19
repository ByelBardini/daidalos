use std::fs;

use daidalos_api::library::{MapId, UnixMillis};

use super::super::fixtures::{START, ScratchDir, new_map};
use super::super::{LocalDatabase, library_path};
use super::*;
use crate::services::{InMemoryThumbnailStore, ThumbnailStoreError};
use crate::test_support::{FixedWallClock, SequentialIdSource};

const DAY: i64 = 86_400_000;

fn opener(scratch: &ScratchDir, now: i64) -> LocalLibraryOpener {
    opener_with(scratch, now, Arc::new(InMemoryThumbnailStore::default()))
}

fn opener_with(
    scratch: &ScratchDir,
    now: i64,
    thumbnails: Arc<dyn ThumbnailStore>,
) -> LocalLibraryOpener {
    LocalLibraryOpener::under(
        Some(scratch.path().to_path_buf()),
        Arc::new(SequentialIdSource::default()),
        Arc::new(FixedWallClock::at(UnixMillis::new(now))),
        thumbnails,
    )
}

/// Um cache que não consegue apagar nada.
struct UncleanableThumbnailStore;

impl ThumbnailStore for UncleanableThumbnailStore {
    fn latest(&self, _: &MapId) -> Result<Option<(u64, Vec<u8>)>, ThumbnailStoreError> {
        Ok(None)
    }

    fn save(&self, _: &MapId, _: u64, _: &[u8]) -> Result<(), ThumbnailStoreError> {
        Ok(())
    }

    fn keep_only(&self, _: &[MapId]) -> Result<(), ThumbnailStoreError> {
        Err(ThumbnailStoreError::Storage {
            path: "thumbnails".to_owned(),
            reason: "access denied".to_owned(),
        })
    }
}

/// Um `library.db` com um mapa vivo e outro na lixeira desde `START`.
async fn leave_a_live_and_a_trashed_map(scratch: &ScratchDir) -> (MapId, MapId) {
    let database = LocalDatabase::open(&library_path(scratch.path()))
        .await
        .unwrap();
    let library = LocalLibraryRepository::new(
        database.clone(),
        Arc::new(SequentialIdSource::default()),
        Arc::new(FixedWallClock::at(UnixMillis::new(START))),
    );
    let live = library.create_map(&new_map("Cripta", None)).await.unwrap();
    let trashed = library.create_map(&new_map("Adega", None)).await.unwrap();
    library.trash_map(&trashed.id).await.unwrap();
    database.close().await;
    (live.id, trashed.id)
}

fn cache_of(maps: &[&MapId]) -> Arc<InMemoryThumbnailStore> {
    let store = Arc::new(InMemoryThumbnailStore::default());
    for map in maps {
        store.save(map, 1, b"png").unwrap();
    }
    store
}

fn has(store: &InMemoryThumbnailStore, map: &MapId) -> bool {
    store.latest(map).unwrap().is_some()
}

#[tokio::test]
async fn opening_removes_the_thumbnail_of_a_map_that_is_not_in_the_database() {
    let scratch = ScratchDir::new("opener-orphan");
    leave_a_live_and_a_trashed_map(&scratch).await;
    let orphan = MapId::new("gone");
    let store = cache_of(&[&orphan]);

    opener_with(&scratch, START, store.clone())
        .open()
        .await
        .unwrap();

    assert!(!has(&store, &orphan));
}

#[tokio::test]
async fn opening_keeps_the_thumbnails_of_live_and_trashed_maps() {
    let scratch = ScratchDir::new("opener-kept-thumbnails");
    let (live, trashed) = leave_a_live_and_a_trashed_map(&scratch).await;
    let store = cache_of(&[&live, &trashed]);

    opener_with(&scratch, START + 29 * DAY, store.clone())
        .open()
        .await
        .unwrap();

    assert!(has(&store, &live), "live map");
    assert!(has(&store, &trashed), "trashed map");
}

#[tokio::test]
async fn opening_removes_the_thumbnail_of_the_map_it_just_purged() {
    let scratch = ScratchDir::new("opener-purged-thumbnail");
    let (live, trashed) = leave_a_live_and_a_trashed_map(&scratch).await;
    let store = cache_of(&[&live, &trashed]);

    opener_with(&scratch, START + 31 * DAY, store.clone())
        .open()
        .await
        .unwrap();

    assert!(!has(&store, &trashed), "purged map");
    assert!(has(&store, &live), "live map");
}

#[tokio::test]
async fn a_thumbnail_cache_that_cannot_be_cleaned_does_not_stop_the_opening() {
    let scratch = ScratchDir::new("opener-unclean");
    let store = Arc::new(UncleanableThumbnailStore);

    let opened = opener_with(&scratch, START, store).open().await;

    assert!(opened.is_ok());
}

/// Um `library.db` com um mapa na lixeira desde `START`.
async fn leave_a_map_in_the_trash(scratch: &ScratchDir) {
    let database = LocalDatabase::open(&library_path(scratch.path()))
        .await
        .unwrap();
    let library = LocalLibraryRepository::new(
        database.clone(),
        Arc::new(SequentialIdSource::default()),
        Arc::new(FixedWallClock::at(UnixMillis::new(START))),
    );
    let created = library.create_map(&new_map("Adega", None)).await.unwrap();
    library.trash_map(&created.id).await.unwrap();
    database.close().await;
}

#[tokio::test]
async fn opening_purges_what_passed_thirty_days_in_the_trash() {
    let scratch = ScratchDir::new("opener-purge");
    leave_a_map_in_the_trash(&scratch).await;

    let library = opener(&scratch, START + 31 * DAY).open().await.unwrap();

    assert_eq!(library.list_trash().await.unwrap().items.len(), 0);
}

#[tokio::test]
async fn opening_keeps_what_is_still_inside_the_thirty_days() {
    let scratch = ScratchDir::new("opener-keep");
    leave_a_map_in_the_trash(&scratch).await;

    let library = opener(&scratch, START + 29 * DAY).open().await.unwrap();

    assert_eq!(library.list_trash().await.unwrap().items.len(), 1);
}

#[tokio::test]
async fn a_file_that_is_not_a_database_fails_and_is_left_as_it_was() {
    let scratch = ScratchDir::new("opener-corrupt");
    let path = library_path(scratch.path());
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, b"isto nao e um banco sqlite").unwrap();

    let opened = opener(&scratch, START).open().await;

    assert_eq!(opened.err(), Some(LibraryFailure::Storage));
    assert_eq!(fs::read(&path).unwrap(), b"isto nao e um banco sqlite");
}

#[tokio::test]
async fn without_a_data_folder_the_opening_fails() {
    let ids = Arc::new(SequentialIdSource::default());
    let clock = Arc::new(FixedWallClock::at(UnixMillis::new(START)));
    let thumbnails = Arc::new(InMemoryThumbnailStore::default());
    let opener = LocalLibraryOpener::under(None, ids, clock, thumbnails);

    assert_eq!(opener.open().await.err(), Some(LibraryFailure::Storage));
}
