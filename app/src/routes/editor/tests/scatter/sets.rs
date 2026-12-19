//! Os conjuntos na tela: o que o painel pede vira gravação no store e o pincel
//! muda.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use daidalos_core::document::{ObjectAssetId, ObjectRef, ObjectSize};
use dioxus::html::{
    PlatformEventData, SerializedFormData, SerializedHtmlEventConverter, set_event_converter,
};

use super::super::drawing::watched_frame_with;
use super::*;
use crate::services::{
    InMemoryScatterSetStore, ScatterSet, ScatterSetName, ScatterSetStore, ScatterSetStoreError,
    SetBrush, SetObject,
};

const NOT_SAVED: &str = "scatter-set-not-saved";
const UNREADABLE: &str = "scatter-set-unreadable";

/// O store de memória que passa a falhar quando o teste manda.
#[derive(Default)]
struct FailingScatterSetStore {
    sets: InMemoryScatterSetStore,
    refuses_writes: AtomicBool,
    unreadable: AtomicBool,
}

fn refused(flag: &AtomicBool) -> Result<(), ScatterSetStoreError> {
    if !flag.load(Ordering::SeqCst) {
        return Ok(());
    }
    Err(ScatterSetStoreError::Storage {
        path: "scatter-sets.json".to_owned(),
        reason: "disk full".to_owned(),
    })
}

impl ScatterSetStore for FailingScatterSetStore {
    fn list(&self) -> Result<Vec<ScatterSet>, ScatterSetStoreError> {
        refused(&self.unreadable)?;
        self.sets.list()
    }

    fn save(&self, set: ScatterSet) -> Result<(), ScatterSetStoreError> {
        refused(&self.refuses_writes)?;
        self.sets.save(set)
    }

    fn rename(
        &self,
        from: &ScatterSetName,
        to: ScatterSetName,
    ) -> Result<(), ScatterSetStoreError> {
        refused(&self.refuses_writes)?;
        self.sets.rename(from, to)
    }

    fn remove(&self, name: &ScatterSetName) -> Result<(), ScatterSetStoreError> {
        refused(&self.refuses_writes)?;
        self.sets.remove(name)
    }
}

fn name(text: &str) -> ScatterSetName {
    ScatterSetName::new(text).expect("valid name")
}

/// Barril e Caixote, raio 4 e densidade 7.
fn cellar() -> ScatterSet {
    let object = |id: &str| SetObject {
        asset: ObjectRef::Builtin {
            id: ObjectAssetId::new(id).expect("valid id"),
        },
        size: ObjectSize::new(1.0, 1.0).expect("valid size"),
        light: None,
        blocks_light: false,
    };
    let brush = SetBrush {
        radius: 4.0,
        density: 7,
        scale_min: 60,
        scale_max: 110,
        random_rotation: true,
    };
    let objects = vec![object("barril"), object("caixote")];
    ScatterSet::new(name("Adega"), objects, brush).expect("valid set")
}

fn store_with_cellar() -> Arc<FailingScatterSetStore> {
    let store = Arc::new(FailingScatterSetStore::default());
    store.save(cellar()).expect("saved");
    store
}

fn opened(store: &Arc<FailingScatterSetStore>) -> Scene {
    let store: Arc<dyn ScatterSetStore> = store.clone();
    scene_over(watched_frame_with(|dom| {
        dom.provide_root_context(store);
    }))
}

impl Scene {
    fn refresh(&mut self) {
        let none = mount(&mut VirtualDom::new(|| rsx! {}));
        let older = std::mem::replace(&mut self.tool, none);
        self.tool = rerender(&mut self.dom).and(older);
    }

    fn click(&mut self, action: &str) {
        mouse(
            &self.dom,
            "click",
            self.tool.with_attr("data-action", action),
        );
        self.refresh();
    }

    fn form_event(&mut self, event_name: &str, id: &str, value: &str) {
        let target = self.tool.with_attr("id", id);
        set_event_converter(Box::new(SerializedHtmlEventConverter));
        let data = SerializedFormData::new(value.to_owned(), Vec::new());
        let event = PlatformEventData::new(Box::new(data));
        self.dom
            .runtime()
            .handle_event(event_name, Event::new(Rc::new(event), true), target);
        self.refresh();
    }

    fn choose(&mut self, value: &str) {
        self.form_event("change", "scatter-set", value);
    }

    fn type_name(&mut self, text: &str) {
        let field = self.tool.with_attr("id", "scatter-set-name");
        type_text(&self.dom, field, text);
        self.refresh();
    }

    fn submit(&mut self) {
        self.form_event("submit", "scatter-set-form", "");
    }

    fn set_radius(&mut self, value: &str) {
        let radius = self.tool.with_attr("aria-label", "Raio");
        type_text(&self.dom, radius, value);
        self.refresh();
    }

    fn marks(&self) -> usize {
        self.html().matches("aria-pressed=\"true\"><img").count()
    }

    fn shows_chosen(&self, set: &str) -> bool {
        self.html()
            .contains(&format!("<option value=\"{set}\" selected"))
    }

    /// Se o aviso da chave `key` está na tela.
    fn warns(&self, key: &str) -> bool {
        let translator = crate::i18n::Translator::pt_br().expect("pt-BR loads");
        self.html().contains(&translator.tr(key))
    }
}

fn names(store: &FailingScatterSetStore) -> Vec<String> {
    let sets = store.sets.list().expect("listed");
    sets.iter()
        .map(|set| set.name().as_str().to_owned())
        .collect()
}

#[test]
fn without_a_store_the_panel_has_no_sets() {
    let html = Scene::marked().html();
    assert!(!html.contains("scatter-set"), "{html}");
}

#[test]
fn choosing_a_set_marks_its_blocks_and_sets_the_bar() {
    let mut scene = opened(&store_with_cellar());
    scene.choose("Adega");
    let html = scene.html();
    assert_eq!(scene.marks(), 2, "{html}");
    for text in [
        r#"aria-label="Raio: valor" value="4""#,
        r#"aria-label="Densidade: valor" value="7""#,
    ] {
        assert!(html.contains(text), "{text}: {html}");
    }
    assert!(scene.shows_chosen("Adega"), "{html}");
    assert!(!html.contains("data-action=\"save-changes\""), "{html}");
}

#[test]
fn saving_new_writes_the_brush_and_leaves_the_set_chosen() {
    let store = Arc::new(FailingScatterSetStore::default());
    let mut scene = opened(&store);
    scene.pick("Barril");
    scene.click("save-new");
    scene.type_name("Entulho");
    scene.submit();
    assert_eq!(names(&store), ["Entulho"]);
    assert_eq!(store.sets.list().expect("listed")[0].objects().len(), 1);
    assert!(scene.shows_chosen("Entulho"), "{}", scene.html());
}

#[test]
fn a_saved_set_is_listed_when_the_editor_opens_again() {
    let store = Arc::new(FailingScatterSetStore::default());
    let mut scene = opened(&store);
    scene.pick("Barril");
    scene.click("save-new");
    scene.type_name("Entulho");
    scene.submit();
    let mut again = opened(&store);
    again.choose("Entulho");
    assert_eq!(again.marks(), 1, "{}", again.html());
}

#[test]
fn saving_changes_writes_the_bar_over_the_chosen_set() {
    let store = store_with_cellar();
    let mut scene = opened(&store);
    scene.choose("Adega");
    scene.set_radius("2");
    scene.click("save-changes");
    let sets = store.sets.list().expect("listed");
    assert_eq!(sets.len(), 1);
    assert!((sets[0].brush().radius - 2.0).abs() < f32::EPSILON);
    assert!(scene.shows_chosen("Adega"), "{}", scene.html());
}

#[test]
fn a_repeated_name_keeps_the_dialog_and_writes_nothing() {
    let store = store_with_cellar();
    let mut scene = opened(&store);
    scene.pick("Barril");
    scene.click("save-new");
    scene.type_name("adega");
    scene.submit();
    assert!(
        scene.html().contains("scatter-set-form"),
        "{}",
        scene.html()
    );
    assert_eq!(store.sets.list().expect("listed"), [cellar()]);
}

#[test]
fn renaming_keeps_the_set_chosen_under_the_new_name() {
    let store = store_with_cellar();
    let mut scene = opened(&store);
    scene.choose("Adega");
    scene.click("rename");
    scene.type_name("Porão");
    scene.submit();
    assert_eq!(names(&store), ["Porão"]);
    assert!(scene.shows_chosen("Porão"), "{}", scene.html());
}

#[test]
fn removing_goes_back_to_no_set_and_keeps_the_marks() {
    let store = store_with_cellar();
    let mut scene = opened(&store);
    scene.choose("Adega");
    scene.click("remove");
    scene.submit();
    assert_eq!(names(&store), Vec::<String>::new());
    assert_eq!(scene.marks(), 2, "{}", scene.html());
    assert!(!scene.html().contains("<option value=\"Adega\""));
}

#[test]
fn choosing_no_set_keeps_the_marks_and_drops_the_set_actions() {
    let mut scene = opened(&store_with_cellar());
    scene.choose("Adega");
    scene.choose("");
    let html = scene.html();
    assert_eq!(scene.marks(), 2, "{html}");
    assert!(scene.shows_chosen(""), "{html}");
    assert!(!html.contains("data-action=\"rename\""), "{html}");
}

#[test]
fn a_failed_write_shows_the_error_until_the_next_one_works() {
    let store = store_with_cellar();
    let mut scene = opened(&store);
    scene.choose("Adega");
    scene.set_radius("2");
    store.refuses_writes.store(true, Ordering::SeqCst);
    scene.click("save-changes");
    assert!(scene.warns(NOT_SAVED), "{}", scene.html());
    assert_eq!(store.sets.list().expect("listed"), [cellar()]);
    store.refuses_writes.store(false, Ordering::SeqCst);
    scene.click("save-changes");
    assert!(!scene.warns(NOT_SAVED), "{}", scene.html());
}

#[test]
fn an_unreadable_index_leaves_only_the_warning() {
    let store = store_with_cellar();
    store.unreadable.store(true, Ordering::SeqCst);
    let scene = opened(&store);
    assert!(scene.warns(UNREADABLE), "{}", scene.html());
    assert!(!scene.html().contains("data-action=\"save-new\""));
}
