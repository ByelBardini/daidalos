use std::path::{Path, PathBuf};

use daidalos_core::document::{Color, ContentHash, LightSource, ObjectSize};
use daidalos_core::library::TagName;

use super::*;
use crate::services::{LocalObjectStore, ObjectPack, ObjectStore};

/// Pasta de dados própria de cada teste, apagada no fim.
struct TempData(PathBuf);

impl TempData {
    fn new(test: &str) -> Self {
        let name = format!("daidalos-kits-{}-{test}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }

    fn objects(&self) -> PathBuf {
        self.0.join("objects")
    }

    fn store(&self) -> LocalKitStore {
        LocalKitStore::at(self.objects().join("kits"))
    }

    fn index(&self) -> PathBuf {
        self.objects().join("kits").join("index.json")
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempData {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn hash(byte: &str) -> ContentHash {
    ContentHash::from_hex(&byte.repeat(32)).expect("64 hex digits")
}

fn kit(name: &str) -> Kit {
    Kit {
        name: name.to_owned(),
        objects: vec![
            KitObject {
                hash: hash("ab"),
                name: "Tocha".to_owned(),
                group: Some("luzes".to_owned()),
                size: ObjectSize::new(0.5, 1.5).expect("in range"),
                light: Some(LightSource::DEFAULT),
                blocks_light: false,
                tags: vec![TagName::new("Fogo").expect("valid tag")],
            },
            KitObject {
                hash: hash("cd"),
                name: "Pilar".to_owned(),
                group: None,
                size: ObjectSize::new(2.0, 2.0).expect("in range"),
                light: None,
                blocks_light: true,
                tags: Vec::new(),
            },
        ],
        textures: vec![KitTexture {
            hash: hash("ef"),
            name: "Gelo rachado".to_owned(),
            group: Some("chão".to_owned()),
            average: Color::from_hex("#a0c4ff").expect("hex"),
        }],
    }
}

fn names(store: &dyn KitStore) -> Vec<String> {
    let kits = store.list().expect("readable");
    kits.into_iter().map(|kit| kit.name).collect()
}

#[test]
fn missing_index_lists_nothing() {
    let data = TempData::new("missing");
    assert_eq!(data.store().list(), Ok(vec![]));
}

#[test]
fn saved_kits_survive_reopening_in_alphabetical_order_ignoring_case() {
    let data = TempData::new("reopen");
    let store = data.store();
    store.save(kit("zigurate")).expect("writable");
    store.save(kit("Masmorra gelada")).expect("writable");
    assert_eq!(
        data.store().list(),
        Ok(vec![kit("Masmorra gelada"), kit("zigurate")])
    );
}

#[test]
fn index_lives_in_the_root_and_leaves_no_draft_behind() {
    let data = TempData::new("layout");
    data.store().save(kit("Gelo")).expect("writable");
    let mut files: Vec<_> = std::fs::read_dir(data.objects().join("kits"))
        .into_iter()
        .flatten()
        .map(|entry| entry.expect("readable").path())
        .collect();
    files.sort();
    let lock = data.index().with_extension("json.lock");
    assert_eq!(files, vec![data.index(), lock]);
}

#[test]
fn saving_the_same_name_with_other_case_and_spaces_replaces_the_kit() {
    let data = TempData::new("same-name");
    let store = data.store();
    store.save(kit("Masmorra gelada")).expect("writable");
    let updated = Kit {
        textures: vec![],
        ..kit("masmorra gelada ")
    };
    store.save(updated).expect("writable");
    let expected = Kit {
        textures: vec![],
        ..kit("masmorra gelada")
    };
    assert_eq!(store.list(), Ok(vec![expected]));
}

#[test]
fn accented_capitals_count_as_the_same_name() {
    let store = InMemoryKitStore::default();
    store.save(kit("Ágora")).expect("memory");
    store.save(kit("ágora")).expect("memory");
    assert_eq!(names(&store), ["ágora"]);
}

#[test]
fn remove_drops_the_kit_and_keeps_the_images_on_disk() {
    let data = TempData::new("remove");
    let images = LocalObjectStore::at(data.objects());
    let barrel = ObjectPack::find("barril").expect("in the pack");
    let image = images.keep(barrel.bytes).expect("valid");
    let store = data.store();
    let mut removed = kit("Gelo");
    removed.objects[0].hash = image.hash.clone();
    store.save(removed).expect("writable");
    store.save(kit("Lava")).expect("writable");
    store.remove("Gelo").expect("writable");
    assert_eq!(names(&store), ["Lava"]);
    assert!(data.objects().join(image.hash.as_str()).is_file());
}

#[test]
fn remove_matches_the_name_without_case_or_outer_spaces() {
    let store = InMemoryKitStore::default();
    store.save(kit("Masmorra gelada")).expect("memory");
    store.remove(" MASMORRA GELADA").expect("memory");
    assert_eq!(names(&store), Vec::<String>::new());
}

#[test]
fn removing_an_unknown_name_is_ok() {
    let data = TempData::new("unknown");
    let store = data.store();
    assert_eq!(store.remove("Nada"), Ok(()));
    store.save(kit("Gelo")).expect("writable");
    assert_eq!(store.remove("Nada"), Ok(()));
    assert_eq!(names(&store), ["Gelo"]);
}

#[test]
fn corrupted_index_cites_the_path_and_is_never_overwritten() {
    let data = TempData::new("corrupted");
    std::fs::create_dir_all(data.objects().join("kits")).expect("writable");
    std::fs::write(data.index(), "{not json").expect("writable");
    let store = data.store();
    let path = data.index().display().to_string();
    let results = [
        store.list().map(|_| ()),
        store.save(kit("Gelo")),
        store.remove("Gelo"),
    ];
    for result in results {
        assert!(
            matches!(&result, Err(KitStoreError::CorruptIndex { path: cited, .. }) if *cited == path),
            "expected CorruptIndex at {path}, got {result:?}"
        );
    }
    let kept = std::fs::read_to_string(data.index()).expect("kept");
    assert_eq!(kept, "{not json");
}

#[test]
fn folder_that_cannot_be_created_cites_the_path() {
    let data = TempData::new("blocked");
    std::fs::create_dir_all(data.path()).expect("writable");
    let blocker = data.path().join("blocker");
    std::fs::write(&blocker, b"file, not dir").expect("writable");
    let error = LocalKitStore::at(blocker.join("kits"))
        .save(kit("Gelo"))
        .expect_err("parent is a file");
    assert!(matches!(error, KitStoreError::Storage { .. }), "{error}");
    assert!(error.to_string().contains("blocker"), "{error}");
}

#[test]
fn memory_store_matches_the_file_store() {
    let data = TempData::new("parity");
    let stores: [Box<dyn KitStore>; 2] = [
        Box::new(data.store()),
        Box::new(InMemoryKitStore::default()),
    ];
    for store in stores {
        store.save(kit("lava")).expect("writable");
        store.save(kit(" Gelo ")).expect("writable");
        store.save(kit("LAVA")).expect("writable");
        assert_eq!(store.list(), Ok(vec![kit("Gelo"), kit("LAVA")]));
        store.remove("gelo").expect("writable");
        assert_eq!(store.list(), Ok(vec![kit("LAVA")]));
    }
}

#[test]
fn index_written_before_tags_opens_with_no_tags() {
    let data = TempData::new("untagged");
    let store = data.store();
    store.save(kit("Gelo")).expect("writable");
    let text = std::fs::read_to_string(data.index()).expect("written");
    let mut index: serde_json::Value = serde_json::from_str(&text).expect("valid json");
    strip_key(&mut index, "tags");
    std::fs::write(data.index(), index.to_string()).expect("writable");
    let kits = store.list().expect("old index opens");
    assert!(kits[0].objects.iter().all(|object| object.tags.is_empty()));
    assert_eq!(kits[0].objects.len(), 2);
}

fn strip_key(value: &mut serde_json::Value, key: &str) {
    match value {
        serde_json::Value::Object(fields) => {
            fields.remove(key);
            fields.values_mut().for_each(|field| strip_key(field, key));
        }
        serde_json::Value::Array(items) => items.iter_mut().for_each(|item| strip_key(item, key)),
        _ => {}
    }
}
