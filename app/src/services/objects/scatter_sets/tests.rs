use std::path::PathBuf;

use daidalos_core::document::{ContentHash, LightSource, ObjectAssetId, ObjectRef, ObjectSize};

use super::*;

/// Pasta de dados própria de cada teste, apagada no fim.
struct TempData(PathBuf);

impl TempData {
    fn new(test: &str) -> Self {
        let name = format!("daidalos-scatter-sets-{}-{test}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }

    fn store(&self) -> LocalScatterSetStore {
        LocalScatterSetStore::at(self.0.clone())
    }

    fn file(&self) -> PathBuf {
        self.0.join("scatter-sets.json")
    }
}

impl Drop for TempData {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn name(text: &str) -> ScatterSetName {
    ScatterSetName::new(text).expect("valid name")
}

fn brush() -> SetBrush {
    SetBrush {
        radius: 2.5,
        density: 4,
        scale_min: 50,
        scale_max: 150,
        random_rotation: false,
    }
}

fn barrel() -> SetObject {
    SetObject {
        asset: ObjectRef::Builtin {
            id: ObjectAssetId::new("barril").expect("valid id"),
        },
        size: ObjectSize::new(1.0, 1.0).expect("in range"),
        light: None,
        blocks_light: true,
    }
}

fn torch() -> SetObject {
    SetObject {
        asset: ObjectRef::Upload {
            hash: ContentHash::from_hex(&"ab".repeat(32)).expect("64 hex digits"),
        },
        size: ObjectSize::new(0.5, 1.5).expect("in range"),
        light: Some(LightSource::DEFAULT),
        blocks_light: false,
    }
}

fn set(text: &str) -> ScatterSet {
    ScatterSet::new(name(text), vec![barrel()], brush()).expect("valid set")
}

fn names(store: &dyn ScatterSetStore) -> Vec<String> {
    let sets = store.list().expect("readable");
    sets.iter()
        .map(|set| set.name().as_str().to_owned())
        .collect()
}

/// As mesmas regras valem para o arquivo e para o fake.
fn on_both_stores(test: &str, scenario: impl Fn(&dyn ScatterSetStore)) {
    let data = TempData::new(test);
    scenario(&data.store());
    scenario(&InMemoryScatterSetStore::default());
}

#[test]
fn list_without_a_file_is_empty() {
    let data = TempData::new("no-file");
    assert_eq!(data.store().list(), Ok(Vec::new()));
}

#[test]
fn list_is_alphabetical_ignoring_case() {
    on_both_stores("order", |store| {
        for text in ["pântano", "Floresta", "adega", "Bosque"] {
            store.save(set(text)).expect("saved");
        }
        assert_eq!(names(store), ["adega", "Bosque", "Floresta", "pântano"]);
    });
}

#[test]
fn saved_set_comes_back_with_light_blocking_and_brush_after_reopening() {
    let data = TempData::new("round-trip");
    let saved =
        ScatterSet::new(name("Cripta"), vec![torch(), barrel()], brush()).expect("valid set");
    data.store().save(saved.clone()).expect("saved");
    assert_eq!(data.store().list(), Ok(vec![saved]));
    assert!(!data.0.join("scatter-sets.json.tmp").exists());
}

#[test]
fn saving_the_same_name_in_another_case_replaces_the_set() {
    on_both_stores("replace", |store| {
        store.save(set("Floresta")).expect("saved");
        let newer = ScatterSet::new(name("FLORESTA"), vec![torch()], brush()).expect("valid set");
        store.save(newer.clone()).expect("saved");
        assert_eq!(store.list(), Ok(vec![newer]));
    });
}

#[test]
fn rename_moves_the_set_to_its_new_place_keeping_the_content() {
    on_both_stores("rename", |store| {
        store.save(set("Adega")).expect("saved");
        store.save(set("Bosque")).expect("saved");
        store
            .rename(&name("adega"), name("Cripta"))
            .expect("renamed");
        assert_eq!(store.list(), Ok(vec![set("Bosque"), set("Cripta")]));
    });
}

#[test]
fn rename_to_the_name_of_another_set_is_refused_and_changes_nothing() {
    on_both_stores("rename-taken", |store| {
        store.save(set("Adega")).expect("saved");
        store.save(set("Bosque")).expect("saved");
        let refused = store.rename(&name("Adega"), name("BOSQUE"));
        let taken = ScatterSetStoreError::NameTaken {
            name: "BOSQUE".to_owned(),
        };
        assert_eq!(refused, Err(taken));
        assert_eq!(names(store), ["Adega", "Bosque"]);
    });
}

#[test]
fn rename_changing_only_the_case_works() {
    on_both_stores("rename-case", |store| {
        store.save(set("adega")).expect("saved");
        assert_eq!(store.rename(&name("adega"), name("Adega")), Ok(()));
        assert_eq!(names(store), ["Adega"]);
    });
}

#[test]
fn rename_of_a_missing_set_is_refused_citing_the_name() {
    on_both_stores("rename-missing", |store| {
        let refused = store.rename(&name("Sumido"), name("Novo"));
        let missing = ScatterSetStoreError::NotFound {
            name: "Sumido".to_owned(),
        };
        assert_eq!(refused, Err(missing));
    });
}

#[test]
fn remove_takes_only_the_named_set_ignoring_case() {
    on_both_stores("remove", |store| {
        store.save(set("Adega")).expect("saved");
        store.save(set("Bosque")).expect("saved");
        store.remove(&name("ADEGA")).expect("removed");
        assert_eq!(names(store), ["Bosque"]);
    });
}

#[test]
fn remove_of_a_missing_set_is_ok() {
    on_both_stores("remove-missing", |store| {
        assert_eq!(store.remove(&name("Sumido")), Ok(()));
        assert_eq!(store.list(), Ok(Vec::new()));
    });
}

#[test]
fn corrupt_file_is_an_error_and_no_write_touches_it() {
    let data = TempData::new("corrupt");
    std::fs::create_dir_all(&data.0).expect("temp dir");
    std::fs::write(data.file(), "[{ not json").expect("written");
    let store = data.store();
    let corrupt = |result: Result<(), ScatterSetStoreError>| {
        matches!(result, Err(ScatterSetStoreError::CorruptFile { .. }))
    };
    assert!(corrupt(store.list().map(drop)));
    assert!(corrupt(store.save(set("Adega"))));
    assert!(corrupt(store.rename(&name("a"), name("b"))));
    assert!(corrupt(store.remove(&name("a"))));
    let kept = std::fs::read_to_string(data.file()).expect("still there");
    assert_eq!(kept, "[{ not json");
}

#[test]
fn file_holding_a_set_without_objects_is_corrupt() {
    let data = TempData::new("invalid-set");
    std::fs::create_dir_all(&data.0).expect("temp dir");
    let json = r#"[{"name":"Vazio","objects":[],"brush":{"radius":1.5,"density":3,
        "scale_min":60,"scale_max":110,"random_rotation":true}}]"#;
    std::fs::write(data.file(), json).expect("written");
    let error = data.store().list().expect_err("refused").to_string();
    assert!(error.contains("1..=100 objects, got 0"), "{error}");
}

#[test]
fn name_is_trimmed_and_accepts_eighty_characters() {
    assert_eq!(name("  Floresta ").as_str(), "Floresta");
    assert!(ScatterSetName::new(&"ç".repeat(80)).is_ok());
}

#[test]
fn empty_long_or_control_name_is_refused_citing_the_value() {
    for value in ["", "   ", &"a".repeat(81), "a\tb"] {
        let refused = ScatterSetError::Name {
            value: value.to_owned(),
        };
        assert_eq!(ScatterSetName::new(value), Err(refused), "{value:?}");
    }
}

#[test]
fn set_accepts_one_to_a_hundred_objects() {
    let with = |count| ScatterSet::new(name("Adega"), vec![barrel(); count], brush());
    assert_eq!(with(0), Err(ScatterSetError::ObjectCount { count: 0 }));
    assert!(with(1).is_ok());
    assert!(with(100).is_ok());
    assert_eq!(with(101), Err(ScatterSetError::ObjectCount { count: 101 }));
}

#[test]
fn radius_that_json_cannot_hold_is_refused() {
    for radius in [f32::NAN, f32::INFINITY] {
        let odd = SetBrush { radius, ..brush() };
        let refused = ScatterSet::new(name("Adega"), vec![barrel()], odd);
        assert!(matches!(refused, Err(ScatterSetError::Radius { .. })));
    }
}
