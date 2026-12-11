//! Fábricas dos testes do banco local: pasta temporária própria por teste e os
//! stores sobre um banco em memória com relógio e ids previsíveis.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use daidalos_api::folders::CreateFolderRequest;
use daidalos_api::library::{FolderId, UnixMillis};
use daidalos_api::maps::CreateMapRequest;
use daidalos_api::tags::CreateTagRequest;
use daidalos_core::library::{FolderName, MapName, TagName};

use super::{LocalDatabase, LocalFolders, LocalMaps, LocalTags, LocalTrash};
use crate::test_support::{FixedWallClock, SequentialIdSource};

pub(super) const START: i64 = 1_000;

/// Pasta temporária apagada no fim do teste.
pub(super) struct ScratchDir(PathBuf);

impl ScratchDir {
    pub(super) fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "daidalos-library-test-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    pub(super) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(super) struct Library {
    pub(super) database: LocalDatabase,
    pub(super) maps: LocalMaps,
    pub(super) folders: LocalFolders,
    pub(super) tags: LocalTags,
    pub(super) trash: LocalTrash,
    pub(super) clock: Arc<FixedWallClock>,
}

pub(super) async fn library() -> Library {
    library_over(LocalDatabase::in_memory().await.unwrap())
}

pub(super) fn library_over(database: LocalDatabase) -> Library {
    let clock = Arc::new(FixedWallClock::at(UnixMillis::new(START)));
    let ids = Arc::new(SequentialIdSource::default());
    Library {
        maps: LocalMaps::new(database.clone(), ids.clone(), clock.clone()),
        folders: LocalFolders::new(database.clone(), ids.clone(), clock.clone()),
        tags: LocalTags::new(database.clone(), ids, clock.clone()),
        trash: LocalTrash::new(database.clone()),
        database,
        clock,
    }
}

pub(super) fn new_map(name: &str, folder: Option<&FolderId>) -> CreateMapRequest {
    CreateMapRequest {
        name: MapName::new(name).unwrap(),
        folder_id: folder.cloned(),
    }
}

pub(super) fn new_tag(name: &str) -> CreateTagRequest {
    CreateTagRequest {
        name: TagName::new(name).unwrap(),
    }
}

pub(super) fn new_folder(name: &str, parent: Option<&FolderId>) -> CreateFolderRequest {
    CreateFolderRequest {
        name: FolderName::new(name).unwrap(),
        parent_id: parent.cloned(),
    }
}
