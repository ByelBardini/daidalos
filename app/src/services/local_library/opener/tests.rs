use std::fs;

use daidalos_api::library::UnixMillis;

use super::super::fixtures::{START, ScratchDir, new_map};
use super::super::{LocalDatabase, library_path};
use super::*;
use crate::test_support::{FixedWallClock, SequentialIdSource};

const DAY: i64 = 86_400_000;

fn opener(scratch: &ScratchDir, now: i64) -> LocalLibraryOpener {
    LocalLibraryOpener::under(
        Some(scratch.path().to_path_buf()),
        Arc::new(SequentialIdSource::default()),
        Arc::new(FixedWallClock::at(UnixMillis::new(now))),
    )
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
    let opener = LocalLibraryOpener::under(None, ids, clock);

    assert_eq!(opener.open().await.err(), Some(LibraryFailure::Storage));
}
