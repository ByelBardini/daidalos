use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use daidalos_core::document::{ContentHash, ObjectRef, ObjectSize};
use daidalos_core::library::TagName;
use dioxus::core::ElementId;
use dioxus::html::Modifiers;
use dioxus::prelude::*;

use super::super::catalog::pack_ref;
use super::super::{ObjectsPanel, ObjectsPanelEvent, ObjectsPanelState};
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{
    Listeners, mount, mouse, press_with, rerender, type_text,
};
use crate::services::{
    AssetTagStore, AssetTagStoreError, AssetTags, InMemoryAssetTagStore, InMemoryKitStore,
    InMemoryObjectStore, Kit, KitObject, KitStore, ObjectPack, ObjectStore,
};
use crate::state::{KitPorts, use_kit_contexts};

/// Fake: o índice das tags não abre.
struct UnreadableTagStore;

impl AssetTagStore for UnreadableTagStore {
    fn all(&self) -> Result<AssetTags, AssetTagStoreError> {
        Err(AssetTagStoreError::CorruptFile {
            path: "tags.json".to_owned(),
            reason: "not a list".to_owned(),
        })
    }

    fn set(&self, _: &ObjectRef, _: Vec<TagName>) -> Result<(), AssetTagStoreError> {
        self.all().map(drop)
    }
}

/// Fake: lê, mas não grava.
struct ReadOnlyTagStore;

impl AssetTagStore for ReadOnlyTagStore {
    fn all(&self) -> Result<AssetTags, AssetTagStoreError> {
        Ok(AssetTags::default())
    }

    fn set(&self, _: &ObjectRef, _: Vec<TagName>) -> Result<(), AssetTagStoreError> {
        Err(AssetTagStoreError::Storage {
            path: "tags.json".to_owned(),
            reason: "read only".to_owned(),
        })
    }
}

#[derive(Clone)]
struct Scene {
    ports: KitPorts,
    events: Rc<RefCell<Vec<ObjectsPanelEvent>>>,
    /// Teclas que passaram do painel (chegariam aos atalhos do editor).
    keys: Rc<Cell<u32>>,
}

impl PartialEq for Scene {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.events, &other.events)
    }
}

#[component]
fn Hosted(scene: Scene) -> Element {
    let ports = scene.ports.clone();
    use_kit_contexts(move || ports);
    let events = scene.events.clone();
    let keys = scene.keys.clone();
    rsx! {
        div { onkeydown: move |_| keys.set(keys.get() + 1),
            ObjectsPanel {
                state: ObjectsPanelState::default(),
                on_event: move |event| events.borrow_mut().push(event),
            }
        }
    }
}

struct Mounted {
    dom: VirtualDom,
    listeners: Listeners,
    scene: Scene,
}

fn no_listeners() -> Listeners {
    mount(&mut VirtualDom::new(|| rsx! {}))
}

impl Mounted {
    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    fn refresh(&mut self) {
        let older = std::mem::replace(&mut self.listeners, no_listeners());
        self.listeners = rerender(&mut self.dom).and(older);
    }

    fn element(&self, attr: &str, value: &str) -> ElementId {
        self.listeners.with_attr(attr, value)
    }

    fn fire(&mut self, event: &str, attr: &str, value: &str) {
        mouse(&self.dom, event, self.element(attr, value));
        self.refresh();
    }

    fn click(&mut self, label: &str) {
        self.fire("click", "aria-label", label);
    }

    fn search(&mut self, text: &str) {
        let field = self.element("aria-label", "Buscar objeto");
        type_text(&self.dom, field, text);
        self.refresh();
    }

    /// Abre o diálogo pelo "…" do bloco.
    fn open_tags_of(&mut self, name: &str) {
        self.click(&format!("Ações de {name}"));
        self.fire("click", "class", "menu__item menu__item--focused");
    }

    /// Digita a tag no diálogo aberto e aperta Enter.
    fn create_tag(&mut self, name: &str) {
        let field = self.listeners.of("input")[0];
        type_text(&self.dom, field, name);
        self.refresh();
        press_with(&self.dom, field, Key::Enter, Modifiers::empty());
        self.refresh();
    }

    fn save_tags(&mut self) {
        self.fire("click", "class", "primary-button primary-button--inline");
    }
}

fn tag(name: &str) -> TagName {
    TagName::new(name).expect("valid tag")
}

fn builtin(id: &str) -> ObjectRef {
    pack_ref(ObjectPack::find(id).expect("in the pack")).expect("valid id")
}

fn hash() -> ContentHash {
    ContentHash::from_hex(&"1".repeat(64)).expect("64 hex digits")
}

/// Um kit com um objeto "Trono velho" que o `kit.json` marcou "floresta".
fn throne_kit() -> Kit {
    Kit {
        name: "Ruínas".to_owned(),
        objects: vec![KitObject {
            hash: hash(),
            name: "Trono velho".to_owned(),
            group: None,
            size: ObjectSize::new(1.0, 1.0).expect("valid size"),
            light: None,
            blocks_light: false,
            tags: vec![tag("floresta")],
        }],
        textures: Vec::new(),
    }
}

fn mounted(store: Option<Arc<dyn AssetTagStore>>, kits: Vec<Kit>) -> Mounted {
    let kit_store = Arc::new(InMemoryKitStore::default());
    for kit in kits {
        kit_store.save(kit).expect("in memory");
    }
    let scene = Scene {
        ports: KitPorts::in_memory(kit_store),
        events: Rc::default(),
        keys: Rc::default(),
    };
    let props = HostedProps {
        scene: scene.clone(),
    };
    let mut dom = VirtualDom::new_with_props(Hosted, props);
    let objects: Arc<dyn ObjectStore> = Arc::new(InMemoryObjectStore::default());
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    dom.provide_root_context(objects);
    if let Some(store) = store {
        dom.provide_root_context(store);
    }
    let listeners = mount(&mut dom);
    Mounted {
        dom,
        listeners,
        scene,
    }
}

fn store_with(entries: &[(&str, &[&str])]) -> Arc<InMemoryAssetTagStore> {
    let store = Arc::new(InMemoryAssetTagStore::default());
    for (id, names) in entries {
        let tags = names.iter().map(|name| tag(name)).collect();
        store.set(&builtin(id), tags).expect("in memory");
    }
    store
}

fn panel_with(entries: &[(&str, &[&str])]) -> (Mounted, Arc<InMemoryAssetTagStore>) {
    let store = store_with(entries);
    let port: Arc<dyn AssetTagStore> = store.clone();
    (mounted(Some(port), Vec::new()), store)
}

fn chips(html: &str) -> Vec<String> {
    let pieces = html.split("class=\"tag-chip\"").skip(1);
    pieces
        .filter_map(|piece| piece.split_once('>')?.1.split_once('<'))
        .map(|(name, _)| name.to_owned())
        .collect()
}

#[test]
fn the_tags_in_use_are_listed_in_alphabetical_order() {
    let (panel, _) = panel_with(&[("barril", &["ruína"]), ("bau", &["mobília"])]);
    assert_eq!(chips(&panel.html()), ["mobília", "ruína"]);
}

#[test]
fn without_any_tag_there_is_no_row() {
    let (panel, _) = panel_with(&[]);
    assert!(!panel.html().contains("tag-chips"), "{}", panel.html());
}

#[test]
fn search_finds_by_tag_and_by_name_in_every_theme_and_kit() {
    let port: Arc<dyn AssetTagStore> = store_with(&[("toco", &["pântano"])]);
    let mut panel = mounted(Some(port), vec![throne_kit()]);
    panel.search("FLORESTA");
    let html = panel.html();
    assert!(html.contains("aria-label=\"Trono velho\""), "{html}");
    panel.search("pantano");
    let html = panel.html();
    assert!(html.contains("aria-label=\"Toco\""), "{html}");
    assert!(!html.contains("aria-label=\"Barril\""), "{html}");
    panel.search("trono");
    let html = panel.html();
    assert!(html.contains("aria-label=\"Trono velho\""), "{html}");
}

#[test]
fn a_chip_fills_the_search_and_a_second_click_clears_it() {
    let (mut panel, _) = panel_with(&[("toco", &["mobília"])]);
    panel.fire("click", "data-tag", "mobília");
    let html = panel.html();
    assert!(html.contains("value=\"mobília\""), "{html}");
    assert_eq!(html.matches("aria-pressed=\"true\"").count(), 1, "{html}");
    assert!(!html.contains("aria-label=\"Barril\""), "{html}");
    panel.fire("click", "data-tag", "mobília");
    let html = panel.html();
    assert!(html.contains("aria-label=\"Barril\""), "{html}");
    assert!(!html.contains("aria-pressed=\"true\""), "{html}");
}

#[test]
fn the_menu_opens_the_dialog_with_the_marked_tags_and_saving_writes() {
    let (mut panel, store) = panel_with(&[("barril", &["madeira"]), ("toco", &["pântano"])]);
    panel.open_tags_of("Barril");
    let html = panel.html();
    assert!(html.contains("Tags de “Barril”"), "{html}");
    assert!(html.contains("1 de 20 tags<"), "{html}");
    panel.create_tag("adega");
    panel.save_tags();
    let saved = store.all().expect("in memory");
    assert_eq!(
        saved.effective(&builtin("barril"), &[]),
        [tag("madeira"), tag("adega")]
    );
    let html = panel.html();
    assert!(!html.contains("role=\"dialog\""), "{html}");
    assert_eq!(chips(&html), ["adega", "madeira", "pântano"]);
}

#[test]
fn right_click_opens_the_menu() {
    let (mut panel, _) = panel_with(&[]);
    assert!(!panel.html().contains("role=\"menu\""));
    panel.fire("contextmenu", "data-cell", "Barril");
    let html = panel.html();
    assert!(html.contains("role=\"menu\""), "{html}");
    assert!(html.contains("Tags…"), "{html}");
}

#[test]
fn the_more_button_does_not_pick_the_object_nor_leak_keys() {
    let (mut panel, _) = panel_with(&[]);
    let more = panel.element("aria-label", "Ações de Barril");
    press_with(
        &panel.dom,
        more,
        Key::Character("x".into()),
        Modifiers::empty(),
    );
    panel.click("Ações de Barril");
    assert!(panel.scene.events.borrow().is_empty());
    assert_eq!(panel.scene.keys.get(), 0);
}

#[test]
fn an_unreadable_index_warns_and_searches_only_by_name() {
    let mut panel = mounted(Some(Arc::new(UnreadableTagStore)), vec![throne_kit()]);
    let html = panel.html();
    let text = "Não deu para ler suas tags. A busca segue pelo nome e nada foi apagado.";
    assert!(html.contains(text), "{html}");
    assert!(!html.contains("Ações de Barril"), "{html}");
    assert!(!html.contains("tag-chips"), "{html}");
    panel.search("floresta");
    assert!(!panel.html().contains("Trono velho"), "{}", panel.html());
    panel.search("trono");
    assert!(panel.html().contains("Trono velho"), "{}", panel.html());
}

#[test]
fn a_refused_write_says_the_tags_were_not_saved() {
    let mut panel = mounted(Some(Arc::new(ReadOnlyTagStore)), Vec::new());
    panel.open_tags_of("Barril");
    panel.create_tag("adega");
    panel.save_tags();
    let html = panel.html();
    assert!(html.contains("Não deu para salvar as tags."), "{html}");
    assert!(!html.contains("role=\"dialog\""), "{html}");
}

#[test]
fn without_a_store_the_panel_has_no_menu_nor_tags() {
    let panel = mounted(None, vec![throne_kit()]);
    let html = panel.html();
    assert!(!html.contains("object-cell"), "{html}");
    assert!(!html.contains("tag-chips"), "{html}");
    assert!(html.contains("placeholder=\"Buscar objeto…\""), "{html}");
}
