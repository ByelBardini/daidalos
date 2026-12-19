use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use daidalos_core::document::{ContentHash, ObjectRef};
use dioxus::core::ElementId;
use dioxus::html::{
    PlatformEventData, SerializedFormData, SerializedHtmlEventConverter, set_event_converter,
};

use super::catalog::{pack_ref, theme_key};
use super::import::{ImportButton, default_width};
use super::*;
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{Listeners, mount, mouse, rerender, type_text};
use crate::services::{
    FilePickError, InMemoryObjectStore, ObjectPack, ObjectStore, PickedTexture, ScriptedFilePicker,
    TextureFilePicker,
};

/// O que o painel emitiu, na ordem.
#[derive(Clone, Default)]
struct Emitted(Rc<RefCell<Vec<ObjectsPanelEvent>>>);

impl PartialEq for Emitted {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[component]
fn Panel(chosen: Vec<ObjectRef>, placed: Vec<ObjectRef>, emitted: Emitted) -> Element {
    let events = emitted.0.clone();
    rsx! {
        ObjectsPanel {
            state: ObjectsPanelState { chosen, placed, sets: None },
            on_event: move |event| events.borrow_mut().push(event),
        }
    }
}

struct Mounted {
    dom: VirtualDom,
    listeners: Listeners,
    emitted: Emitted,
    store: Arc<InMemoryObjectStore>,
}

fn no_listeners() -> Listeners {
    mount(&mut VirtualDom::new(|| rsx! {}))
}

impl Mounted {
    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    /// Aplica os eventos; os ouvintes novos ficam na frente dos antigos.
    fn refresh(&mut self) {
        let older = std::mem::replace(&mut self.listeners, no_listeners());
        self.listeners = rerender(&mut self.dom).and(older);
    }

    fn click(&mut self, label: &str) {
        let target = self.listeners.with_attr("aria-label", label);
        mouse(&self.dom, "click", target);
        self.refresh();
    }

    fn type_into(&mut self, attr: &str, value: &str, text: &str) {
        type_text(&self.dom, self.listeners.with_attr(attr, value), text);
        self.refresh();
    }

    fn form_event(&mut self, name: &str, target: ElementId, value: &str) {
        set_event_converter(Box::new(SerializedHtmlEventConverter));
        let data = SerializedFormData::new(value.to_owned(), Vec::new());
        let event = PlatformEventData::new(Box::new(data));
        self.dom
            .runtime()
            .handle_event(name, Event::new(Rc::new(event), true), target);
        self.refresh();
    }

    fn pick_theme(&mut self, value: &str) {
        self.click("Tema");
        mouse(
            &self.dom,
            "click",
            self.listeners.with_attr("data-value", value),
        );
        self.refresh();
    }

    fn submit_import(&mut self) {
        let form = self.listeners.with_attr("id", "import-object-form");
        self.form_event("submit", form, "");
    }
}

fn mounted_with(
    chosen: Vec<ObjectRef>,
    placed: Vec<ObjectRef>,
    answers: Vec<Result<PickedTexture, FilePickError>>,
) -> Mounted {
    let emitted = Emitted::default();
    let props = PanelProps {
        chosen,
        placed,
        emitted: emitted.clone(),
    };
    let mut dom = VirtualDom::new_with_props(Panel, props);
    let store = Arc::new(InMemoryObjectStore::default());
    let port: Arc<dyn ObjectStore> = store.clone();
    let picker: Arc<dyn TextureFilePicker> = Arc::new(ScriptedFilePicker::new(answers));
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    dom.provide_root_context(port);
    dom.provide_root_context(picker);
    let listeners = mount(&mut dom);
    Mounted {
        dom,
        listeners,
        emitted,
        store,
    }
}

fn panel() -> Mounted {
    mounted_with(Vec::new(), Vec::new(), Vec::new())
}

fn picking(name: &str, bytes: Vec<u8>) -> Mounted {
    let answer = Ok(PickedTexture::Picked {
        bytes,
        name: name.to_owned(),
    });
    mounted_with(Vec::new(), Vec::new(), vec![answer])
}

fn pack_bytes(id: &str) -> Vec<u8> {
    ObjectPack::find(id).expect("in the pack").bytes.to_vec()
}

fn builtin(id: &str) -> ObjectRef {
    pack_ref(ObjectPack::find(id).expect("in the pack")).expect("valid id")
}

fn absent_upload() -> ObjectRef {
    let hash = ContentHash::from_hex(&"a".repeat(64)).expect("64 hex digits");
    ObjectRef::Upload { hash }
}

/// Um PNG cujo cabeçalho declara `width` × `height`, com o CRC refeito.
fn png_declaring(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = pack_bytes("barril");
    bytes[16..20].copy_from_slice(&width.to_be_bytes());
    bytes[20..24].copy_from_slice(&height.to_be_bytes());
    let mut crc = u32::MAX;
    for byte in &bytes[12..29] {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    bytes[29..33].copy_from_slice(&(!crc).to_be_bytes());
    bytes
}

#[test]
fn every_pack_object_and_theme_has_a_translation() {
    let translator = Translator::pt_br().expect("loads");
    let themes = ObjectTheme::ALL.map(theme_key);
    let keys = ObjectPack::all().iter().map(|object| object.name_key);
    for key in keys.chain(themes) {
        assert_ne!(translator.tr(key), key, "missing text for {key}");
    }
}

#[test]
fn changing_the_theme_changes_the_grid() {
    let mut panel = panel();
    assert!(panel.html().contains("Barril"));
    assert!(!panel.html().contains("Pinheiro"));
    panel.pick_theme("nature");
    assert!(panel.html().contains("Pinheiro"), "{}", panel.html());
    assert!(!panel.html().contains("Barril"), "{}", panel.html());
}

#[test]
fn your_objects_in_the_theme_list_hides_the_pack() {
    let mut panel = panel();
    panel.pick_theme("uploads");
    assert!(!panel.html().contains("class=\"object-tile\""));
    assert!(panel.html().contains("Nenhum objeto importado."));
}

#[test]
fn search_without_accent_finds_the_chest_in_any_theme() {
    let mut panel = panel();
    panel.pick_theme("nature");
    panel.type_into("aria-label", "Buscar objeto", "bau");
    assert!(panel.html().contains("Baú"), "{}", panel.html());
    assert!(!panel.html().contains("Pinheiro"), "{}", panel.html());
}

#[test]
fn search_without_result_says_so() {
    let mut panel = panel();
    panel.type_into("aria-label", "Buscar objeto", "dragão");
    let html = panel.html();
    assert!(html.contains("Nenhum objeto com esse nome."), "{html}");
    assert!(!html.contains("Nenhum objeto importado."), "{html}");
}

#[test]
fn without_uploads_the_panel_says_what_it_accepts() {
    let html = panel().html();
    let text = "Nenhum objeto importado. Aceita PNG, WebP e JPG até 4 MB e 2048 × 2048 px.";
    assert!(html.contains(text), "{html}");
}

#[test]
fn clicking_an_object_emits_its_reference_and_size() {
    let mut panel = panel();
    panel.click("Mesa de pedra");
    let object = ObjectPack::find("mesa-de-pedra").expect("in the pack");
    let choice = ObjectChoice::of_pack(object).expect("valid id");
    let events = panel.emitted.0.borrow().clone();
    assert_eq!(events, vec![ObjectsPanelEvent::Pick(choice)]);
}

#[test]
fn the_chosen_object_is_the_only_one_pressed() {
    let panel = mounted_with(vec![builtin("bau")], Vec::new(), Vec::new());
    let html = panel.html();
    assert_eq!(html.matches("aria-pressed=\"true\"").count(), 1, "{html}");
    let pressed = html
        .split("<button")
        .find(|piece| piece.contains("aria-pressed=\"true\""))
        .expect("one pressed");
    assert!(pressed.contains("aria-label=\"Baú\""), "{pressed}");
}

#[test]
fn one_absent_object_is_announced_in_the_singular() {
    let placed = vec![absent_upload(), builtin("bau")];
    let panel = mounted_with(Vec::new(), placed, Vec::new());
    let text =
        "1 objeto deste mapa não está neste computador. Importe o arquivo de novo para vê-lo.";
    assert!(panel.html().contains(text), "{}", panel.html());
}

#[test]
fn absent_objects_are_counted_one_by_one() {
    let placed = vec![absent_upload(), absent_upload()];
    let panel = mounted_with(Vec::new(), placed, Vec::new());
    let html = panel.html();
    assert!(
        html.contains("2 objetos deste mapa não estão neste computador."),
        "{html}"
    );
}

#[test]
fn with_every_object_present_there_is_no_warning() {
    let panel = mounted_with(Vec::new(), vec![builtin("bau")], Vec::new());
    assert!(!panel.html().contains("deste mapa"));
}

#[test]
fn importing_disables_the_button() {
    let mut dom = VirtualDom::new(|| rsx! { ImportButton { busy: true, on_start: |()| {} } });
    dom.provide_root_context(Translator::pt_br().expect("loads"));
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("Importando…"), "{html}");
    assert!(html.contains("disabled"), "{html}");
}

#[test]
fn cancelling_the_file_picker_changes_nothing() {
    let mut panel = panel();
    let before = panel.html();
    panel.click("Importar imagem…");
    assert_eq!(panel.html(), before);
    assert!(panel.emitted.0.borrow().is_empty());
}

#[test]
fn a_too_large_image_is_refused_with_its_size() {
    let mut panel = picking("enorme.png", png_declaring(4096, 3072));
    panel.click("Importar imagem…");
    let html = panel.html();
    let text = "A imagem tem 4096 × 3072 px; use até 2048 × 2048 px.";
    assert!(html.contains(text), "{html}");
    assert!(!html.contains("role=\"dialog\""), "{html}");
}

#[test]
fn default_width_is_pixels_over_140_inside_the_limits() {
    for (pixels, cells) in [(420, 3.0), (600, 4.29), (10, 0.25), (4000, 20.0)] {
        assert_eq!(default_width(pixels), cells, "{pixels} px");
    }
}

#[test]
fn the_dialog_shows_the_file_the_default_width_and_the_size_on_the_map() {
    let mut panel = picking("mesa-do-capitao.png", pack_bytes("mesa-larga"));
    panel.click("Importar imagem…");
    let html = panel.html();
    assert!(
        html.contains("mesa-do-capitao.png · 600 × 400 px"),
        "{html}"
    );
    assert!(html.contains("value=\"mesa-do-capitao\""), "{html}");
    assert!(html.contains("value=\"4,29\""), "{html}");
    panel.type_into("id", "import-object-width", "3");
    let html = panel.html();
    assert!(html.contains("No mapa: 3 × 2 células"), "{html}");
}

#[test]
fn confirming_stores_the_object_lists_it_and_emits_imported() {
    let mut panel = picking("mesa-do-capitao.png", pack_bytes("mesa-larga"));
    panel.click("Importar imagem…");
    panel.type_into("id", "import-object-width", "3");
    panel.submit_import();
    let stored = panel.store.list().expect("in memory");
    assert_eq!(stored.len(), 1);
    assert_eq!(
        (stored[0].size.width(), stored[0].size.height()),
        (3.0, 2.0)
    );
    let html = panel.html();
    assert!(!html.contains("role=\"dialog\""), "{html}");
    assert!(html.contains("aria-label=\"mesa-do-capitao\""), "{html}");
    let events = panel.emitted.0.borrow().clone();
    assert_eq!(events, vec![ObjectsPanelEvent::Imported]);
}

#[test]
fn a_width_out_of_range_keeps_the_dialog_with_the_reason() {
    let mut panel = picking("mesa.png", pack_bytes("mesa-larga"));
    panel.click("Importar imagem…");
    panel.type_into("id", "import-object-width", "30");
    panel.submit_import();
    let html = panel.html();
    assert!(
        html.contains("Use uma largura de 0,25 a 20 células."),
        "{html}"
    );
    assert!(html.contains("role=\"dialog\""), "{html}");
    assert_eq!(panel.store.list().expect("in memory").len(), 0);
}
