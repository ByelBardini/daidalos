use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

use daidalos_core::document::{Color, ContentHash, ObjectSize};
use dioxus::core::ElementId;
use dioxus::html::{
    PlatformEventData, SerializedFormData, SerializedHtmlEventConverter, set_event_converter,
};
use dioxus::prelude::*;

use super::super::{ObjectChoice, ObjectsPanel, ObjectsPanelEvent, ObjectsPanelState};
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{Listeners, mount, mouse, rerender, type_text};
use crate::services::{
    InMemoryKitStore, InMemoryObjectStore, Kit, KitObject, KitStore, KitTexture, ObjectPack,
    ObjectStore, ScriptedFolderPicker,
};
use crate::state::{ExportExecutor, KitDriver, KitPorts, use_kit_contexts};

/// Guarda o trabalho sem rodá-lo: a importação fica em andamento.
#[derive(Default)]
struct HeldKitJobs(Mutex<Vec<Box<dyn FnOnce() + Send>>>);

impl ExportExecutor for HeldKitJobs {
    fn run(&self, job: Box<dyn FnOnce() + Send>) {
        let mut jobs = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        jobs.push(job);
    }
}

#[derive(Clone)]
struct Scene {
    ports: KitPorts,
    events: Rc<RefCell<Vec<ObjectsPanelEvent>>>,
    driver: Rc<RefCell<Option<KitDriver>>>,
}

impl PartialEq for Scene {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.events, &other.events)
    }
}

#[component]
fn Hosted(scene: Scene) -> Element {
    let ports = scene.ports.clone();
    let driver = use_kit_contexts(move || ports);
    scene.driver.replace(Some(driver));
    let events = scene.events.clone();
    rsx! {
        ObjectsPanel {
            state: ObjectsPanelState::default(),
            on_event: move |event| events.borrow_mut().push(event),
        }
    }
}

struct Mounted {
    dom: VirtualDom,
    listeners: Listeners,
    scene: Scene,
    kits: Arc<InMemoryKitStore>,
    jobs: Arc<HeldKitJobs>,
}

fn no_listeners() -> Listeners {
    mount(&mut VirtualDom::new(|| rsx! {}))
}

impl Mounted {
    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    /// Aplica os eventos e devolve só os ouvintes deste render.
    fn render(&mut self) -> Listeners {
        rerender(&mut self.dom)
    }

    fn refresh(&mut self) {
        let newer = self.render();
        let older = std::mem::replace(&mut self.listeners, no_listeners());
        self.listeners = newer.and(older);
    }

    fn click(&mut self, label: &str) {
        let target = self.listeners.with_attr("aria-label", label);
        mouse(&self.dom, "click", target);
        self.refresh();
    }

    fn search(&mut self, text: &str) {
        let field = self.listeners.with_attr("aria-label", "Buscar objeto");
        type_text(&self.dom, field, text);
        self.refresh();
    }

    fn pick_theme(&mut self, value: &str) {
        let select = self.listeners.with_attr("aria-label", "Tema");
        set_event_converter(Box::new(SerializedHtmlEventConverter));
        let data = SerializedFormData::new(value.to_owned(), Vec::new());
        let event = PlatformEventData::new(Box::new(data));
        self.dom
            .runtime()
            .handle_event("change", Event::new(Rc::new(event), true), select);
        self.refresh();
    }

    fn imported_count(&self) -> usize {
        let events = self.scene.events.borrow();
        let imported = |event: &&ObjectsPanelEvent| **event == ObjectsPanelEvent::Imported;
        events.iter().filter(imported).count()
    }
}

fn hash(digit: char) -> ContentHash {
    ContentHash::from_hex(&digit.to_string().repeat(64)).expect("64 hex digits")
}

fn object(digit: char, name: &str, group: Option<&str>) -> KitObject {
    KitObject {
        hash: hash(digit),
        name: name.to_owned(),
        group: group.map(str::to_owned),
        size: ObjectSize::new(2.0, 3.0).expect("valid size"),
        light: None,
        blocks_light: false,
    }
}

fn texture(name: &str) -> KitTexture {
    KitTexture {
        hash: hash('f'),
        name: name.to_owned(),
        group: None,
        average: Color::rgb(0, 0, 0),
    }
}

fn frozen() -> Kit {
    let mut objects = vec![
        object('1', "Pilar partido", None),
        object('2', "Trono de gelo", Some("móveis")),
        object('3', "Mesa do jarl", Some("móveis")),
    ];
    for name in [
        "Estalagmite",
        "Cristal",
        "Bloco",
        "Ossos",
        "Geada",
        "Entulho",
    ] {
        objects.push(object('4', name, Some("caverna")));
    }
    Kit {
        name: "Masmorra gelada".to_owned(),
        objects,
        textures: ["Gelo", "Neve", "Lama", "Rocha"].map(texture).to_vec(),
    }
}

fn ship() -> Kit {
    Kit {
        name: "Navio pirata".to_owned(),
        objects: vec![object('5', "Canhão", None)],
        textures: Vec::new(),
    }
}

fn mounted_over(kits: Vec<Kit>, images: Arc<InMemoryObjectStore>) -> Mounted {
    let store = Arc::new(InMemoryKitStore::default());
    for kit in kits {
        store.save(kit).expect("in memory");
    }
    let jobs = Arc::new(HeldKitJobs::default());
    let ports = KitPorts {
        picker: Arc::new(ScriptedFolderPicker::new(vec![Some(PathBuf::from("Gelo"))])),
        executor: jobs.clone(),
        ..KitPorts::in_memory(store.clone())
    };
    let scene = Scene {
        ports,
        events: Rc::default(),
        driver: Rc::default(),
    };
    let props = HostedProps {
        scene: scene.clone(),
    };
    let mut dom = VirtualDom::new_with_props(Hosted, props);
    let images: Arc<dyn ObjectStore> = images;
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    dom.provide_root_context(images);
    let listeners = mount(&mut dom);
    Mounted {
        dom,
        listeners,
        scene,
        kits: store,
        jobs,
    }
}

fn panel() -> Mounted {
    mounted_over(vec![frozen(), ship()], Arc::default())
}

fn open_frozen() -> Mounted {
    let mut panel = panel();
    panel.pick_theme("kit:Masmorra gelada");
    panel
}

fn position_of(html: &str, text: &str) -> usize {
    let found = html.find(text);
    assert!(found.is_some(), "no {text}: {html}");
    found.unwrap_or_default()
}

#[test]
fn the_kits_are_a_group_between_the_set_and_your_objects() {
    let html = panel().html();
    let at = |text: &str| position_of(&html, text);
    let group = at("<optgroup label=\"Kits\"");
    assert!(at("Cidade e porto") < group, "{html}");
    let (frozen, ship) = (
        at(">Masmorra gelada</option>"),
        at(">Navio pirata</option>"),
    );
    assert!(group < frozen && frozen < ship, "{html}");
    assert!(ship < at(">Seus objetos</option>"), "{html}");
}

#[test]
fn without_any_kit_there_is_no_group() {
    let panel = mounted_over(Vec::new(), Arc::default());
    let html = panel.html();
    assert!(!html.contains("optgroup"), "{html}");
    assert!(html.contains("Importar kit…"), "{html}");
}

#[test]
fn without_the_host_the_panel_is_todays() {
    let mut dom = VirtualDom::new(|| {
        rsx! { ObjectsPanel { state: ObjectsPanelState::default(), on_event: |_| {} } }
    });
    dom.provide_root_context(Translator::pt_br().expect("loads"));
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("Importar imagem…"), "{html}");
    for absent in ["optgroup", "Importar kit…", "kit-"] {
        assert!(!html.contains(absent), "{absent}: {html}");
    }
}

#[test]
fn the_open_kit_shows_its_counts_and_the_remove_button() {
    let html = open_frozen().html();
    assert!(html.contains("9 objetos · 4 texturas"), "{html}");
    assert!(html.contains("Remover kit"), "{html}");
}

#[test]
fn the_open_kit_shows_root_objects_first_then_each_subfolder() {
    let html = open_frozen().html();
    let at = |text: &str| position_of(&html, text);
    let furniture = at("<p class=\"kit-group\">móveis</p>");
    let cave = at("<p class=\"kit-group\">caverna</p>");
    assert!(at("Pilar partido") < furniture, "{html}");
    assert!(furniture < at("Trono de gelo") && at("Trono de gelo") < cave);
    assert!(furniture < at("Mesa do jarl") && at("Mesa do jarl") < cave);
    assert!(cave < at("Estalagmite"), "{html}");
    assert_eq!(html.matches("class=\"kit-group\"").count(), 2, "{html}");
}

#[test]
fn the_open_kit_shows_only_its_own_objects() {
    let html = open_frozen().html();
    for absent in ["Barril", "Canhão", "Nenhum objeto importado."] {
        assert!(!html.contains(absent), "{absent}: {html}");
    }
}

#[test]
fn a_kit_with_only_textures_says_where_they_are() {
    let kit = Kit {
        objects: Vec::new(),
        ..frozen()
    };
    let mut panel = mounted_over(vec![kit], Arc::default());
    panel.pick_theme("kit:Masmorra gelada");
    let html = panel.html();
    let text = "Este kit só tem texturas. Elas aparecem na aba Textura.";
    assert!(html.contains(text), "{html}");
}

#[test]
fn clicking_a_kit_object_emits_the_choice_with_its_lighting() {
    let pillar = KitObject {
        blocks_light: true,
        ..object('1', "Pilar partido", None)
    };
    let kit = Kit {
        objects: vec![pillar.clone()],
        ..frozen()
    };
    let mut panel = mounted_over(vec![kit], Arc::default());
    panel.pick_theme("kit:Masmorra gelada");
    panel.click("Pilar partido");
    let choice = ObjectChoice {
        asset: daidalos_core::document::ObjectRef::Upload { hash: hash('1') },
        size: pillar.size,
        light: None,
        blocks_light: true,
    };
    let events = panel.scene.events.borrow().clone();
    assert_eq!(events, vec![ObjectsPanelEvent::Pick(choice)]);
}

#[test]
fn search_without_accent_finds_an_object_of_a_kit_that_is_not_open() {
    let mut panel = panel();
    panel.search("tronó");
    let html = panel.html();
    assert!(html.contains("aria-label=\"Trono de gelo\""), "{html}");
    assert!(html.contains("Masmorra gelada</p>"), "{html}");
    assert!(!html.contains("Navio pirata</p>"), "{html}");
    assert!(!html.contains("Nenhum objeto com esse nome."), "{html}");
}

#[test]
fn search_inside_an_open_kit_still_finds_the_set() {
    let mut panel = open_frozen();
    panel.search("bau");
    assert!(panel.html().contains("Baú"), "{}", panel.html());
}

#[test]
fn an_image_on_disk_is_the_thumbnail() {
    let images = Arc::new(InMemoryObjectStore::default());
    let bytes = ObjectPack::find("barril").expect("in the pack").bytes;
    let kept = images.keep(bytes).expect("valid image");
    let kit = Kit {
        objects: vec![KitObject {
            hash: kept.hash,
            ..object('1', "Pilar partido", None)
        }],
        ..frozen()
    };
    let mut panel = mounted_over(vec![kit], images);
    panel.pick_theme("kit:Masmorra gelada");
    let html = panel.html();
    assert!(html.contains("src=\"data:image/png;base64,"), "{html}");
}

#[test]
fn an_image_missing_from_disk_is_a_tile_without_thumbnail() {
    let html = open_frozen().html();
    assert!(html.contains("aria-label=\"Trono de gelo\""), "{html}");
    assert!(!html.contains("data:image"), "{html}");
    assert!(!html.contains("role=\"alert\""), "{html}");
}

#[test]
fn import_kit_asks_the_driver_and_shows_the_job_above_the_buttons() {
    let mut panel = panel();
    panel.click("Importar kit…");
    let jobs = panel.jobs.0.lock().expect("not poisoned").len();
    assert_eq!(jobs, 1);
    let html = panel.html();
    let job = html.find("Cancelar").expect("the running job is shown");
    let buttons = html.find("class=\"kit-actions\"").expect("the buttons");
    assert!(job < buttons, "{html}");
    let button = html
        .split("<button")
        .find(|piece| piece.contains("Importar kit…"))
        .expect("the import button");
    assert!(button.contains("disabled"), "{button}");
}

#[test]
fn idle_the_import_kit_button_is_enabled() {
    let html = panel().html();
    let button = html
        .split("<button")
        .find(|piece| piece.contains("Importar kit…"))
        .expect("the import button");
    assert!(!button.contains("disabled"), "{button}");
}

/// Abre a confirmação e devolve os botões dela: Cancelar, Remover kit.
fn confirmation(panel: &mut Mounted) -> Vec<ElementId> {
    let target = panel.listeners.with_attr("aria-label", "Remover kit");
    mouse(&panel.dom, "click", target);
    let mut buttons = panel.render().of("click");
    // O Dioxus monta os nós dinâmicos de trás para frente: o último id é o primeiro botão.
    buttons.sort_by_key(|id| std::cmp::Reverse(id.0));
    buttons
}

#[test]
fn remove_kit_asks_before_removing() {
    let mut panel = open_frozen();
    confirmation(&mut panel);
    let html = panel.html();
    assert!(html.contains("Remover o kit “Masmorra gelada”?"), "{html}");
    assert_eq!(panel.kits.list().expect("in memory").len(), 2);
}

#[test]
fn cancelling_the_removal_keeps_the_kit_open() {
    let mut panel = open_frozen();
    let buttons = confirmation(&mut panel);
    mouse(&panel.dom, "click", buttons[0]);
    panel.refresh();
    let html = panel.html();
    assert!(!html.contains("alertdialog"), "{html}");
    assert!(html.contains("9 objetos · 4 texturas"), "{html}");
    assert_eq!(panel.kits.list().expect("in memory").len(), 2);
}

#[test]
fn confirming_removes_the_kit_and_goes_back_to_the_dungeon() {
    let mut panel = open_frozen();
    let buttons = confirmation(&mut panel);
    mouse(&panel.dom, "click", buttons[1]);
    panel.refresh();
    assert_eq!(panel.kits.list().expect("in memory"), vec![ship()]);
    let html = panel.html();
    assert!(!html.contains("alertdialog"), "{html}");
    assert!(html.contains("Barril"), "{html}");
    assert!(!html.contains(">Masmorra gelada</option>"), "{html}");
}

#[test]
fn an_open_kit_removed_elsewhere_falls_back_to_the_dungeon() {
    let mut panel = open_frozen();
    let driver = panel.scene.driver.borrow().clone().expect("mounted");
    panel
        .dom
        .in_scope(ScopeId::ROOT, || driver.remove("Masmorra gelada"))
        .expect("in memory");
    panel.refresh();
    assert!(panel.html().contains("Barril"), "{}", panel.html());
}

#[test]
fn a_catalog_that_never_changed_emits_nothing() {
    let mut panel = panel();
    panel.refresh();
    panel.refresh();
    assert_eq!(panel.imported_count(), 0);
}

#[test]
fn a_new_catalog_revision_emits_imported_once() {
    let mut panel = panel();
    panel.refresh();
    let driver = panel.scene.driver.borrow().clone().expect("mounted");
    panel.dom.in_scope(ScopeId::ROOT, || driver.retry());
    panel.refresh();
    panel.refresh();
    assert_eq!(panel.imported_count(), 1);
    panel.search("bau");
    panel.refresh();
    assert_eq!(panel.imported_count(), 1);
}
