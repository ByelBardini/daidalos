use std::path::PathBuf;

use daidalos_core::document::{ContentHash, ObjectAssetId, ObjectRef, ObjectSize};
use daidalos_core::library::TagName;

use super::super::{Kit, KitObject};
use super::*;

/// Pasta de dados própria de cada teste, apagada no fim.
struct TempData(PathBuf);

impl TempData {
    fn new(test: &str) -> Self {
        let name = format!("daidalos-asset-tags-{}-{test}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }

    fn store(&self) -> LocalAssetTagStore {
        LocalAssetTagStore::at(self.0.clone())
    }

    fn file(&self) -> PathBuf {
        self.0.join("tags.json")
    }
}

impl Drop for TempData {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// As mesmas regras valem para o arquivo e para o fake.
fn on_both_stores(test: &str, scenario: impl Fn(&dyn AssetTagStore)) {
    let data = TempData::new(test);
    scenario(&data.store());
    scenario(&InMemoryAssetTagStore::default());
}

fn tags(texts: &[&str]) -> Vec<TagName> {
    texts
        .iter()
        .map(|text| TagName::new(text).expect("valid tag"))
        .collect()
}

fn numbered(count: usize) -> Vec<TagName> {
    (0..count)
        .map(|index| TagName::new(&format!("tag {index}")).expect("valid tag"))
        .collect()
}

fn hash(pair: &str) -> ContentHash {
    ContentHash::from_hex(&pair.repeat(32)).expect("64 hex digits")
}

fn upload(pair: &str) -> ObjectRef {
    ObjectRef::Upload { hash: hash(pair) }
}

fn barrel() -> ObjectRef {
    ObjectRef::Builtin {
        id: ObjectAssetId::new("barril").expect("valid id"),
    }
}

fn kit(name: &str, objects: &[(&str, &[&str])]) -> Kit {
    let object = |(pair, names): &(&str, &[&str])| KitObject {
        hash: hash(pair),
        name: "Pilar".to_owned(),
        group: None,
        size: ObjectSize::new(1.0, 1.0).expect("in range"),
        light: None,
        blocks_light: false,
        tags: tags(names),
    };
    Kit {
        name: name.to_owned(),
        objects: objects.iter().map(object).collect(),
        textures: vec![],
    }
}

fn counts(found: Vec<TagCount>) -> Vec<(String, usize)> {
    found
        .into_iter()
        .map(|tag| (tag.name.as_str().to_owned(), tag.objects))
        .collect()
}

#[test]
fn all_without_a_file_is_empty() {
    let data = TempData::new("no-file");
    assert_eq!(data.store().all(), Ok(AssetTags::default()));
}

#[test]
fn set_tags_come_back_for_a_pack_object_and_for_a_hash() {
    on_both_stores("round-trip", |store| {
        store.set(&barrel(), tags(&["madeira"])).expect("saved");
        store
            .set(&upload("ab"), tags(&["gelo", "pedra"]))
            .expect("saved");
        let all = store.all().expect("readable");
        assert_eq!(all.effective(&barrel(), &[]), tags(&["madeira"]));
        assert_eq!(all.effective(&upload("ab"), &[]), tags(&["gelo", "pedra"]));
    });
}

#[test]
fn saved_file_is_read_by_a_new_store_without_leaving_a_draft() {
    let data = TempData::new("reopen");
    data.store()
        .set(&barrel(), tags(&["madeira"]))
        .expect("saved");
    let all = data.store().all().expect("readable");
    assert_eq!(all.effective(&barrel(), &[]), tags(&["madeira"]));
    assert!(!data.0.join("tags.json.tmp").exists());
}

#[test]
fn setting_again_replaces_the_tags_of_that_object() {
    on_both_stores("replace", |store| {
        store.set(&barrel(), tags(&["madeira"])).expect("saved");
        store.set(&barrel(), tags(&["taverna"])).expect("saved");
        let all = store.all().expect("readable");
        assert_eq!(all.effective(&barrel(), &[]), tags(&["taverna"]));
    });
}

#[test]
fn without_a_user_entry_the_first_kit_with_the_image_wins() {
    let kits = [
        kit("Adega", &[("cd", &["outro"])]),
        kit("Bosque", &[("ab", &["floresta"])]),
        kit("Cripta", &[("ab", &["cripta"])]),
    ];
    let all = AssetTags::default();
    assert_eq!(all.effective(&upload("ab"), &kits), tags(&["floresta"]));
    assert_eq!(all.effective(&barrel(), &kits), tags(&[]));
}

#[test]
fn empty_user_list_hides_the_kit_tags_even_after_reimporting() {
    on_both_stores("hide", |store| {
        store.set(&upload("ab"), vec![]).expect("saved");
        let reimported = [kit("Gelo", &[("ab", &["neve"])])];
        let all = store.all().expect("readable");
        assert_eq!(all.effective(&upload("ab"), &reimported), tags(&[]));
    });
}

#[test]
fn user_entry_stays_after_the_kit_is_removed() {
    on_both_stores("removed-kit", |store| {
        store.set(&upload("ab"), tags(&["meu"])).expect("saved");
        let all = store.all().expect("readable");
        let kits = [kit("Gelo", &[("ab", &["neve"])])];
        assert_eq!(all.effective(&upload("ab"), &kits), tags(&["meu"]));
        assert_eq!(all.effective(&upload("ab"), &[]), tags(&["meu"]));
    });
}

#[test]
fn repeated_tags_in_another_case_are_merged_before_counting() {
    on_both_stores("merge", |store| {
        let mut wanted = numbered(19);
        wanted.extend(tags(&["Gelo", "GELO", "TAG 0"]));
        store.set(&barrel(), wanted).expect("twenty distinct");
        let mut kept = numbered(19);
        kept.extend(tags(&["Gelo"]));
        let all = store.all().expect("readable");
        assert_eq!(all.effective(&barrel(), &[]), kept);
    });
}

#[test]
fn the_twenty_first_tag_is_refused_citing_the_count_and_keeps_the_old_ones() {
    on_both_stores("limit", |store| {
        store.set(&barrel(), tags(&["madeira"])).expect("saved");
        let refused = store.set(&barrel(), numbered(21));
        assert_eq!(refused, Err(AssetTagStoreError::TooManyTags { count: 21 }));
        let all = store.all().expect("readable");
        assert_eq!(all.effective(&barrel(), &[]), tags(&["madeira"]));
    });
}

#[test]
fn in_use_counts_each_object_once_across_pack_imports_and_kits() {
    let store = InMemoryAssetTagStore::default();
    store.set(&barrel(), tags(&["madeira"])).expect("saved");
    store
        .set(&upload("ef"), tags(&["Madeira", "Água"]))
        .expect("saved");
    let kits = [
        kit("Adega", &[("ab", &["vinho"]), ("ef", &["ignorada"])]),
        kit("Bosque", &[("ab", &["vinho"]), ("cd", &["Bosque"])]),
    ];
    let listed = [barrel(), upload("ef"), upload("ab"), barrel()];
    let found = store.all().expect("readable").in_use(listed, &kits);
    let expected = [("Bosque", 1), ("madeira", 2), ("vinho", 1), ("Água", 1)];
    let expected = expected.map(|(name, objects)| (name.to_owned(), objects));
    assert_eq!(counts(found), expected);
}

#[test]
fn in_use_leaves_out_tags_of_objects_no_longer_listed() {
    let store = InMemoryAssetTagStore::default();
    store.set(&upload("ab"), tags(&["sumido"])).expect("saved");
    let found = store.all().expect("readable").in_use([barrel()], &[]);
    assert_eq!(found, Vec::new());
}

#[test]
fn corrupt_file_is_an_error_and_set_does_not_touch_it() {
    let data = TempData::new("corrupt");
    std::fs::create_dir_all(&data.0).expect("temp dir");
    std::fs::write(data.file(), "[{ not json").expect("written");
    let store = data.store();
    let read = store.all();
    assert!(matches!(read, Err(AssetTagStoreError::CorruptFile { .. })));
    let written = store.set(&barrel(), vec![]);
    assert!(matches!(
        written,
        Err(AssetTagStoreError::CorruptFile { .. })
    ));
    let kept = std::fs::read_to_string(data.file()).expect("still there");
    assert_eq!(kept, "[{ not json");
}
