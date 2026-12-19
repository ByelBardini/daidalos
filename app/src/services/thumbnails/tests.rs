use std::path::PathBuf;

use daidalos_api::library::MapId;

use super::*;

/// Pasta própria de cada teste, apagada no fim.
struct TempFolder(PathBuf);

impl TempFolder {
    fn new(test: &str) -> Self {
        let name = format!("daidalos-thumbnails-{}-{test}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }

    fn store(&self) -> LocalThumbnailStore {
        LocalThumbnailStore::at(self.0.clone())
    }

    fn put(&self, name: &str) {
        std::fs::create_dir_all(&self.0).expect("temp folder");
        std::fs::write(self.0.join(name), b"x").expect("temp file");
    }

    fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.0)
            .expect("temp folder")
            .map(|entry| {
                entry
                    .expect("entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn map(id: &str) -> MapId {
    MapId::new(id)
}

fn assert_missing_map_has_no_thumbnail(store: &dyn ThumbnailStore) {
    assert_eq!(store.latest(&map("m-1")), Ok(None));
}

fn assert_new_version_replaces_the_old_one(store: &dyn ThumbnailStore) {
    store.save(&map("m-1"), 1, b"one").expect("save");
    assert_eq!(store.latest(&map("m-1")), Ok(Some((1, b"one".to_vec()))));
    store.save(&map("m-1"), 2, b"two").expect("save");
    assert_eq!(store.latest(&map("m-1")), Ok(Some((2, b"two".to_vec()))));
}

fn assert_keep_only_drops_the_unlisted(store: &dyn ThumbnailStore) {
    store.save(&map("m-1"), 1, b"one").expect("save");
    store.save(&map("m-2"), 5, b"five").expect("save");
    store.keep_only(&[map("m-2"), map("m-3")]).expect("keep");
    assert_eq!(store.latest(&map("m-1")), Ok(None));
    assert_eq!(store.latest(&map("m-2")), Ok(Some((5, b"five".to_vec()))));
}

fn assert_path_like_ids_are_refused(store: &dyn ThumbnailStore) {
    for id in ["..", "a/b", "a\\b", "a.b", ""] {
        let refused = Err(ThumbnailStoreError::InvalidMapId { id: id.to_owned() });
        assert_eq!(
            store.latest(&map(id)),
            refused.clone().map(|()| None),
            "{id:?}"
        );
        assert_eq!(store.save(&map(id), 1, b"x"), refused, "{id:?}");
        assert_eq!(store.keep_only(&[map(id)]), refused, "{id:?}");
    }
}

#[test]
fn a_map_without_a_folder_has_no_thumbnail() {
    let folder = TempFolder::new("missing");
    assert_missing_map_has_no_thumbnail(&folder.store());
    assert_eq!(folder.store().keep_only(&[]), Ok(()));
}

#[test]
fn saving_a_new_version_removes_the_previous_file() {
    let folder = TempFolder::new("replace");
    assert_new_version_replaces_the_old_one(&folder.store());
    assert_eq!(folder.names(), ["m-1-2.png"]);
}

#[test]
fn saving_keeps_the_thumbnails_of_maps_whose_id_shares_a_prefix() {
    let folder = TempFolder::new("prefix");
    let store = folder.store();
    store.save(&map("m-1"), 1, b"one").expect("save");
    store.save(&map("m"), 7, b"other").expect("save");
    assert_eq!(folder.names(), ["m-1-1.png", "m-7.png"]);
}

#[test]
fn keep_only_removes_unlisted_maps_and_leaves_strange_files() {
    let folder = TempFolder::new("orphans");
    folder.put("notas.txt");
    folder.put("foto.png");
    assert_keep_only_drops_the_unlisted(&folder.store());
    assert_eq!(folder.names(), ["foto.png", "m-2-5.png", "notas.txt"]);
}

#[test]
fn strange_names_and_leftover_parts_are_not_read() {
    let folder = TempFolder::new("strange");
    for name in [
        "m-1-9.png.part",
        "m-1-x.png",
        "m-1-+9.png",
        "m-1.png",
        "m-1-9.jpg",
    ] {
        folder.put(name);
    }
    assert_missing_map_has_no_thumbnail(&folder.store());
}

#[test]
fn the_highest_version_wins_when_two_files_are_left() {
    let folder = TempFolder::new("highest");
    folder.put("m-1-9.png");
    folder.put("m-1-10.png");
    let found = folder.store().latest(&map("m-1")).expect("read");
    assert_eq!(found.map(|(version, _)| version), Some(10));
}

#[test]
fn a_path_like_id_is_refused_naming_it() {
    let folder = TempFolder::new("refused");
    assert_path_like_ids_are_refused(&folder.store());
}

#[test]
fn a_folder_that_cannot_be_created_is_an_error_naming_it() {
    let folder = TempFolder::new("blocked");
    folder.put("file");
    let blocked = LocalThumbnailStore::at(folder.0.join("file"));
    let error = blocked
        .save(&map("m-1"), 1, b"x")
        .expect_err("not a folder");
    assert!(
        matches!(&error, ThumbnailStoreError::Storage { path, .. } if path.ends_with("file")),
        "{error}"
    );
}

#[test]
fn the_fake_has_no_thumbnail_for_an_unknown_map() {
    assert_missing_map_has_no_thumbnail(&InMemoryThumbnailStore::default());
}

#[test]
fn the_fake_replaces_the_previous_version() {
    assert_new_version_replaces_the_old_one(&InMemoryThumbnailStore::default());
}

#[test]
fn the_fake_keeps_only_the_listed_maps() {
    assert_keep_only_drops_the_unlisted(&InMemoryThumbnailStore::default());
}

#[test]
fn the_fake_refuses_path_like_ids() {
    assert_path_like_ids_are_refused(&InMemoryThumbnailStore::default());
}
