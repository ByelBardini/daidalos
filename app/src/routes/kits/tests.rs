//! A tela Kits por `dioxus-ssr` sobre o índice em memória, e a rota `/kits`
//! no `Router` de verdade.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use daidalos_core::document::{Color, LightSource, ObjectSize};
use dioxus::prelude::*;

use super::kits_screen::KitsScreen;
use crate::i18n::Translator;
use crate::i18n::recording::RecordingSubscriber;
use crate::routes::Route;
use crate::routes::library::fixtures::EventLog;
use crate::routes::library::fixtures::dom_events::{Listeners, mount, mouse, rerender};
use crate::routes::routed_test_app::RoutedApp;
use crate::services::{
    InMemoryKitStore, InMemoryObjectStore, InMemoryTextureStore, Kit, KitObject, KitStore,
    KitStoreError, KitTexture, ObjectPack, ObjectStore, ScriptedFolderPicker, TexturePack,
    TextureStore,
};
use crate::state::{ExportExecutor, KitPorts, use_kit_contexts};
use crate::test_support::ScriptedLibraryRepository;

/// Guarda o trabalho sem rodá-lo: a importação fica em andamento.
#[derive(Default)]
struct HeldExecutor(Mutex<Vec<Box<dyn FnOnce() + Send>>>);

impl ExportExecutor for HeldExecutor {
    fn run(&self, job: Box<dyn FnOnce() + Send>) {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        held.push(job);
    }
}

/// Índice que não lê até alguém mandar ler.
#[derive(Default)]
struct FlakyKitStore {
    kits: InMemoryKitStore,
    readable: Mutex<bool>,
}

impl FlakyKitStore {
    fn heal(&self) {
        *self.readable.lock().unwrap_or_else(PoisonError::into_inner) = true;
    }
}

impl KitStore for FlakyKitStore {
    fn list(&self) -> Result<Vec<Kit>, KitStoreError> {
        if *self.readable.lock().unwrap_or_else(PoisonError::into_inner) {
            return self.kits.list();
        }
        Err(KitStoreError::Storage {
            path: "index.json".to_owned(),
            reason: "locked".to_owned(),
        })
    }

    fn save(&self, kit: Kit) -> Result<(), KitStoreError> {
        self.kits.save(kit)
    }

    fn remove(&self, name: &str) -> Result<(), KitStoreError> {
        self.kits.remove(name)
    }
}

#[derive(Clone)]
struct ScreenCase {
    ports: KitPorts,
    objects: Arc<InMemoryObjectStore>,
    textures: Arc<InMemoryTextureStore>,
}

impl PartialEq for ScreenCase {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.objects, &other.objects)
    }
}

impl ScreenCase {
    fn over(kits: Arc<dyn KitStore>) -> Self {
        Self {
            ports: KitPorts::in_memory(kits),
            objects: Arc::default(),
            textures: Arc::default(),
        }
    }

    fn empty() -> Self {
        Self::over(Arc::new(InMemoryKitStore::default()))
    }

    /// Guarda um kit com as primeiras `objects` imagens do set e as primeiras
    /// `textures` do pacote.
    fn with_kit(self, name: &str, objects: usize, textures: usize) -> Self {
        let object = |bytes: &[u8]| KitObject {
            hash: self.objects.keep(bytes).expect("a pack image").hash,
            name: "Objeto".to_owned(),
            group: None,
            size: ObjectSize::new(1.0, 1.0).expect("in range"),
            light: None::<LightSource>,
            blocks_light: false,
            tags: Vec::new(),
        };
        let texture = |bytes: &[u8]| KitTexture {
            hash: self.textures.import(bytes).expect("a pack image").hash,
            name: "Textura".to_owned(),
            group: None,
            average: Color::from_hex("#a0c4ff").expect("hex"),
        };
        let kit = Kit {
            name: name.to_owned(),
            objects: ObjectPack::all()
                .iter()
                .take(objects)
                .map(|one| object(one.bytes))
                .collect(),
            textures: TexturePack::all()
                .iter()
                .take(textures)
                .map(|one| texture(one.bytes))
                .collect(),
        };
        self.ports.kits.save(kit).expect("saves");
        self
    }

    fn dom(&self) -> VirtualDom {
        let props = HostedScreenProps {
            case: self.clone(),
            log: EventLog::default(),
        };
        let dom = VirtualDom::new_with_props(HostedScreen, props);
        dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
        dom
    }

    fn mounted(&self) -> (VirtualDom, Listeners) {
        let mut dom = self.dom();
        let listeners = mount(&mut dom);
        (dom, listeners)
    }

    fn html(&self) -> String {
        let (html, events) = RecordingSubscriber::capture(|| {
            let (dom, _) = self.mounted();
            dioxus_ssr::render(&dom)
        });
        assert!(!format!("{events:?}").contains("missing"), "{events:?}");
        html
    }

    fn kit_names(&self) -> Vec<String> {
        let kits = self.ports.kits.list().expect("lists");
        kits.into_iter().map(|kit| kit.name).collect()
    }
}

#[component]
fn HostedScreen(case: ScreenCase, log: EventLog) -> Element {
    let ports = case.ports.clone();
    use_kit_contexts(move || ports);
    use_context_provider(|| -> Arc<dyn ObjectStore> { case.objects.clone() });
    use_context_provider(|| -> Arc<dyn TextureStore> { case.textures.clone() });
    let _ = log;
    rsx! {
        KitsScreen { side: rsx! {}, on_library: |()| {} }
    }
}

fn three_kits() -> ScreenCase {
    ScreenCase::empty()
        .with_kit("Masmorra gelada", 6, 4)
        .with_kit("Navio pirata", 2, 1)
        .with_kit("Vilarejo", 1, 0)
}

fn row_of<'a>(html: &'a str, name: &str) -> &'a str {
    let found = html
        .split("<li")
        .find(|row| row.contains(&format!(">{name}</p>")));
    assert!(found.is_some(), "no row for {name}: {html}");
    found.unwrap_or_default()
}

const REMOVE_PIRATE: &str = "Remover o kit “Navio pirata”";

#[test]
fn three_kits_are_counted_in_the_header() {
    let html = three_kits().html();
    assert!(html.contains(">Kits</h1>"), "{html}");
    assert!(html.contains(">3 kits</p>"), "{html}");
    assert!(html.contains("aria-label=\"Kits importados\""), "{html}");
}

#[test]
fn a_row_shows_the_counts_of_its_kit() {
    let html = three_kits().html();
    assert!(
        row_of(&html, "Masmorra gelada").contains("6 objetos · 4 texturas"),
        "{html}"
    );
    assert!(
        row_of(&html, "Navio pirata").contains("2 objetos · 1 textura"),
        "{html}"
    );
}

#[test]
fn a_row_shows_at_most_four_thumbnails() {
    let html = three_kits().html();
    let row = row_of(&html, "Masmorra gelada");
    assert_eq!(
        row.matches("<img class=\"kit-row__cover\"").count(),
        4,
        "{row}"
    );
}

#[test]
fn textures_fill_the_thumbnails_the_objects_leave() {
    let html = three_kits().html();
    let row = row_of(&html, "Navio pirata");
    assert_eq!(
        row.matches("<img class=\"kit-row__cover\"").count(),
        3,
        "{row}"
    );
}

#[test]
fn a_thumbnail_without_its_file_is_only_the_paper() {
    let mut case = three_kits();
    case.objects = Arc::default();
    let html = case.html();
    let row = row_of(&html, "Vilarejo");
    assert!(row.contains("<span class=\"kit-row__cover\""), "{row}");
    assert!(!row.contains("<img"), "{row}");
}

#[test]
fn two_identical_images_in_a_kit_are_two_thumbnails() {
    let case = ScreenCase::empty();
    let hash = case
        .objects
        .keep(ObjectPack::all()[0].bytes)
        .expect("image")
        .hash;
    let twin = KitObject {
        hash,
        name: "Gêmeo".to_owned(),
        group: None,
        size: ObjectSize::new(1.0, 1.0).expect("in range"),
        light: None,
        blocks_light: false,
        tags: Vec::new(),
    };
    let kit = Kit {
        name: "Gêmeos".to_owned(),
        objects: vec![twin.clone(), twin],
        textures: Vec::new(),
    };
    case.ports.kits.save(kit).expect("saves");
    let html = case.html();
    assert_eq!(
        html.matches("<img class=\"kit-row__cover\"").count(),
        2,
        "{html}"
    );
}

#[test]
fn each_remove_button_names_its_kit() {
    let html = three_kits().html();
    for name in ["Masmorra gelada", "Navio pirata", "Vilarejo"] {
        let label = format!("aria-label=\"Remover o kit “{name}”\"");
        assert!(row_of(&html, name).contains(&label), "{name}: {html}");
    }
}

#[test]
fn no_kits_explains_what_a_kit_is_and_offers_to_import() {
    let html = ScreenCase::empty().html();
    for text in [
        "Nenhum kit ainda",
        "Escolha uma pasta com imagens e ela vira um kit: os objetos aparecem no painel Objetos",
        "Importar kit…",
    ] {
        assert!(html.contains(text), "missing {text:?} in {html}");
    }
    assert!(!html.contains("kit-list"), "{html}");
}

#[test]
fn an_unreadable_index_says_so_without_the_technical_reason() {
    let html = ScreenCase::over(Arc::new(FlakyKitStore::default())).html();
    assert!(
        html.contains("Não deu para ler a lista de kits deste computador."),
        "{html}"
    );
    assert!(html.contains("Tentar de novo"), "{html}");
    assert!(!html.contains("locked"), "{html}");
    assert!(!html.contains("Nenhum kit ainda"), "{html}");
}

#[test]
fn try_again_rereads_the_index() {
    let store = Arc::new(FlakyKitStore::default());
    let case = ScreenCase::over(store.clone()).with_kit("Navio pirata", 1, 0);
    let (mut dom, listeners) = case.mounted();
    store.heal();
    mouse(
        &dom,
        "click",
        listeners.with_attr("class", "secondary-button"),
    );
    rerender(&mut dom);
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains(">Navio pirata</p>"), "{html}");
}

#[test]
fn import_asks_the_driver_and_shows_the_running_job() {
    let mut case = ScreenCase::empty();
    case.ports.picker = Arc::new(ScriptedFolderPicker::new(vec![Some(PathBuf::from("Gelo"))]));
    case.ports.executor = Arc::new(HeldExecutor::default());
    let (mut dom, listeners) = case.mounted();
    assert!(!dioxus_ssr::render(&dom).contains("kit-job"));
    let import = listeners.with_attr("class", "primary-button primary-button--inline");
    mouse(&dom, "click", import);
    rerender(&mut dom);
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("class=\"kit-job"), "{html}");
    let button = html
        .split("<button")
        .find(|tag| tag.contains("Importar kit…"))
        .unwrap_or_default();
    assert!(button.contains("disabled=true"), "{button}");
}

#[test]
fn import_is_enabled_with_no_job_running() {
    let html = three_kits().html();
    let button = html
        .split("<button")
        .find(|tag| tag.contains("Importar kit…"))
        .unwrap_or_default();
    assert!(
        !button.is_empty() && !button.contains("disabled=true"),
        "{html}"
    );
}

#[test]
fn remove_opens_the_dialog_for_that_kit_and_removes_nothing_yet() {
    let case = three_kits();
    let (mut dom, listeners) = case.mounted();
    mouse(
        &dom,
        "click",
        listeners.with_attr("aria-label", REMOVE_PIRATE),
    );
    rerender(&mut dom);
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("Remover o kit “Navio pirata”?"), "{html}");
    assert_eq!(case.kit_names().len(), 3);
}

#[test]
fn the_dialog_button_removes_the_kit_and_closes() {
    let case = three_kits();
    let (mut dom, listeners) = case.mounted();
    mouse(
        &dom,
        "click",
        listeners.with_attr("aria-label", REMOVE_PIRATE),
    );
    let dialog = rerender(&mut dom);
    let confirm = dialog.with_attr(
        "class",
        "primary-button primary-button--inline primary-button--destructive",
    );
    mouse(&dom, "click", confirm);
    rerender(&mut dom);
    let html = dioxus_ssr::render(&dom);
    assert_eq!(case.kit_names(), ["Masmorra gelada", "Vilarejo"]);
    assert!(!html.contains("alertdialog"), "{html}");
    assert!(html.contains(">2 kits</p>"), "{html}");
}

#[test]
fn cancelling_the_dialog_keeps_the_kit() {
    let case = three_kits();
    let (mut dom, listeners) = case.mounted();
    mouse(
        &dom,
        "click",
        listeners.with_attr("aria-label", REMOVE_PIRATE),
    );
    let dialog = rerender(&mut dom);
    mouse(&dom, "click", dialog.with_attr("class", "secondary-button"));
    rerender(&mut dom);
    assert!(!dioxus_ssr::render(&dom).contains("alertdialog"));
    assert_eq!(case.kit_names().len(), 3);
}

#[test]
fn the_kits_path_parses_to_the_new_route() {
    assert_eq!("/kits".parse::<Route>().ok(), Some(Route::Kits {}));
}

#[tokio::test]
async fn the_library_crumb_goes_back_to_the_library() {
    let fake = Arc::new(ScriptedLibraryRepository::default());
    let mut app = RoutedApp::at(Route::Kits {}, fake);
    let listeners = mount(&mut app.dom);
    mouse(
        &app.dom,
        "click",
        listeners.with_attr("id", "kits-crumb-library"),
    );
    app.settle().await;
    assert_eq!(app.route(), "/");
}

#[tokio::test]
async fn the_kits_route_marks_kits_as_the_open_item_of_the_side_panel() {
    let fake = Arc::new(ScriptedLibraryRepository::default());
    let mut app = RoutedApp::at(Route::Kits {}, fake);
    let html = app.mount();
    let item = html
        .split("<li")
        .find(|item| item.contains("title=\"Kits\""));
    let item = item.unwrap_or_default();
    assert!(item.contains("aria-current=\"page\""), "{html}");
    assert_eq!(html.matches("aria-current=\"page\"").count(), 1, "{html}");
}
