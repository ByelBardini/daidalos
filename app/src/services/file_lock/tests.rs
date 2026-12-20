use std::sync::mpsc;
use std::time::Duration;

use daidalos_core::document::{ContentHash, ObjectAssetId, ObjectRef, ObjectSize};
use daidalos_core::library::TagName;

use super::*;
use crate::services::{
    AssetTagStore, Kit, KitStore, LocalAssetTagStore, LocalKitStore, LocalObjectStore,
    LocalScatterSetStore, ObjectPack, ObjectStore, ScatterSet, ScatterSetName, ScatterSetStore,
    SetBrush, SetObject,
};

const WRITERS: usize = 8;
const ROUNDS: usize = 5;

/// Uma pasta temporária, apagada no fim.
struct TestFolder(PathBuf);

impl TestFolder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("daidalos-lock-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Cada thread abre o próprio store sobre a mesma pasta, como dois processos.
fn hammer(write: impl Fn(usize) + Sync) {
    std::thread::scope(|scope| {
        for writer in 0..WRITERS {
            let write = &write;
            let mine = writer * ROUNDS..(writer + 1) * ROUNDS;
            scope.spawn(move || mine.for_each(write));
        }
    });
}

fn a_set(name: &str) -> ScatterSet {
    let object = SetObject {
        asset: ObjectRef::Builtin {
            id: ObjectAssetId::new("barril").unwrap(),
        },
        size: ObjectSize::new(1.0, 1.0).unwrap(),
        light: None,
        blocks_light: false,
    };
    let brush = SetBrush {
        radius: 1.5,
        density: 3,
        scale_min: 60,
        scale_max: 110,
        random_rotation: true,
    };
    ScatterSet::new(ScatterSetName::new(name).unwrap(), vec![object], brush).unwrap()
}

#[test]
fn the_lock_keeps_a_second_holder_waiting() {
    let folder = TestFolder::new();
    let index = folder.path().join("nova").join("index.json");
    let held = FileLock::acquire(&index).unwrap();
    let (sender, receiver) = mpsc::channel();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let _second = FileLock::acquire(&index).unwrap();
            sender.send(()).unwrap();
        });
        assert!(receiver.recv_timeout(Duration::from_millis(200)).is_err());
        drop(held);
        receiver.recv_timeout(Duration::from_secs(5)).unwrap();
    });
    assert!(folder.path().join("nova").join("index.json.lock").is_file());
}

#[test]
fn a_folder_that_cannot_exist_is_refused() {
    let folder = TestFolder::new();
    let file = folder.path().join("arquivo");
    std::fs::write(&file, b"x").unwrap();
    assert!(FileLock::acquire(&file.join("index.json")).is_err());
}

#[test]
fn two_object_stores_over_one_folder_lose_no_import() {
    let folder = TestFolder::new();
    let pack = ObjectPack::all();
    hammer(|at| {
        let store = LocalObjectStore::at(folder.path().to_owned());
        store.import(pack[at].bytes, pack[at].id, 1.0).unwrap();
    });
    let listed = LocalObjectStore::at(folder.path().to_owned())
        .list()
        .unwrap();
    assert_eq!(listed.len(), WRITERS * ROUNDS);
}

#[test]
fn two_kit_stores_over_one_folder_lose_no_kit() {
    let folder = TestFolder::new();
    hammer(|at| {
        let kit = Kit {
            name: format!("kit {at}"),
            objects: Vec::new(),
            textures: Vec::new(),
        };
        LocalKitStore::at(folder.path().to_owned())
            .save(kit)
            .unwrap();
    });
    let listed = LocalKitStore::at(folder.path().to_owned()).list().unwrap();
    assert_eq!(listed.len(), WRITERS * ROUNDS);
}

#[test]
fn two_tag_stores_over_one_folder_lose_no_entry() {
    let folder = TestFolder::new();
    let asset = |at: usize| ObjectRef::Upload {
        hash: ContentHash::from_hex(&format!("{at:064x}")).unwrap(),
    };
    hammer(|at| {
        let store = LocalAssetTagStore::at(folder.path().to_owned());
        store
            .set(&asset(at), vec![TagName::new("pedra").unwrap()])
            .unwrap();
    });
    let all = LocalAssetTagStore::at(folder.path().to_owned())
        .all()
        .unwrap();
    for at in 0..WRITERS * ROUNDS {
        assert_eq!(all.effective(&asset(at), &[]).len(), 1, "entry {at}");
    }
}

#[test]
fn two_set_stores_over_one_folder_lose_no_set() {
    let folder = TestFolder::new();
    hammer(|at| {
        let store = LocalScatterSetStore::at(folder.path().to_owned());
        store.save(a_set(&format!("conjunto {at}"))).unwrap();
    });
    let listed = LocalScatterSetStore::at(folder.path().to_owned())
        .list()
        .unwrap();
    assert_eq!(listed.len(), WRITERS * ROUNDS);
}

#[test]
fn a_corrupt_index_stays_as_it_was_under_the_lock() {
    let folder = TestFolder::new();
    let broken = b"{ not a list";
    for name in ["index.json", "tags.json", "scatter-sets.json"] {
        std::fs::write(folder.path().join(name), broken).unwrap();
    }
    let root = folder.path().to_owned();
    let pack = ObjectPack::all();
    let asset = ObjectRef::Builtin {
        id: ObjectAssetId::new("barril").unwrap(),
    };
    assert!(
        LocalObjectStore::at(root.clone())
            .import(pack[0].bytes, "a", 1.0)
            .is_err()
    );
    assert!(
        LocalAssetTagStore::at(root.clone())
            .set(&asset, Vec::new())
            .is_err()
    );
    assert!(LocalScatterSetStore::at(root).save(a_set("a")).is_err());
    for name in ["index.json", "tags.json", "scatter-sets.json"] {
        assert_eq!(
            std::fs::read(folder.path().join(name)).unwrap(),
            broken,
            "{name}"
        );
    }
}
