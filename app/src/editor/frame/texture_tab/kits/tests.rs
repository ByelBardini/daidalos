use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use daidalos_core::document::{
    Color, ContentHash, Paint, Rotation, TextureOffset, TextureRef, TextureScale,
};
use dioxus::prelude::*;

use super::super::TextureTab;
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{Listeners, mount, mouse, rerender};
use crate::services::{InMemoryKitStore, Kit, KitObject, KitStore, KitTexture};
use crate::state::{KitDriver, KitPorts, use_kit_contexts};

const ICE: char = 'a';
const SNOW: char = 'b';
const DECK: char = 'c';
const REMOVE_LABEL: &str = "remove the ice kit";

fn hash(fill: char) -> ContentHash {
    ContentHash::from_hex(&fill.to_string().repeat(64)).expect("64 hex digits")
}

fn texture(fill: char, name: &str) -> KitTexture {
    KitTexture {
        hash: hash(fill),
        name: name.to_owned(),
        group: None,
        average: Color::rgb(0xb9, 0xd8, 0xe2),
    }
}

fn kit(name: &str, textures: Vec<KitTexture>) -> Kit {
    Kit {
        name: name.to_owned(),
        objects: Vec::new(),
        textures,
    }
}

fn two_kits() -> Vec<Kit> {
    vec![
        kit("Navio pirata", vec![texture(DECK, "Convés")]),
        kit(
            "Masmorra gelada",
            vec![texture(ICE, "Gelo rachado"), texture(SNOW, "Neve")],
        ),
    ]
}

/// A pintura de um upload como o documento a guarda: sem nome.
fn used(fill: char) -> Paint {
    Paint::Texture {
        texture: TextureRef::Upload { hash: hash(fill) },
        scale: TextureScale::DEFAULT,
        fallback: Color::rgb(0x7b, 0x5a, 0x3c),
        rotation: Rotation::default(),
        offset: TextureOffset::default(),
    }
}

#[derive(Clone)]
struct Scene {
    kits: Arc<dyn KitStore>,
    paint: Option<Paint>,
    known: Vec<Paint>,
    chosen: Rc<RefCell<Vec<Paint>>>,
}

impl PartialEq for Scene {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.chosen, &other.chosen)
    }
}

impl Scene {
    fn with(kits: Vec<Kit>, paint: Option<Paint>, known: Vec<Paint>) -> Self {
        let store = InMemoryKitStore::default();
        for kit in kits {
            store.save(kit).expect("the in-memory index accepts kits");
        }
        Self {
            kits: Arc::new(store),
            paint,
            known,
            chosen: Rc::default(),
        }
    }
}

#[component]
fn Hosted(scene: Scene) -> Element {
    let kits = scene.kits.clone();
    use_kit_contexts(move || KitPorts::in_memory(kits));
    rsx! {
        Unhosted { scene }
        Remover {}
    }
}

#[component]
fn Remover() -> Element {
    let driver = use_context::<KitDriver>();
    rsx! {
        button {
            aria_label: REMOVE_LABEL.to_owned(),
            onclick: move |_| {
                driver.remove("Masmorra gelada").expect("the in-memory index removes");
            },
        }
    }
}

#[component]
fn Unhosted(scene: Scene) -> Element {
    let picks = scene.chosen.clone();
    rsx! {
        TextureTab {
            paint: scene.paint,
            known: scene.known,
            on_paint: move |picked| picks.borrow_mut().push(picked),
        }
    }
}

fn mounted(root: fn(HostedProps) -> Element, scene: Scene) -> (VirtualDom, Listeners) {
    let mut dom = VirtualDom::new_with_props(root, HostedProps { scene });
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    let listeners = mount(&mut dom);
    (dom, listeners)
}

fn html_of(scene: Scene) -> String {
    let (dom, _) = mounted(Hosted, scene);
    dioxus_ssr::render(&dom)
}

/// O trecho do título `title` até o título seguinte.
fn section<'html>(html: &'html str, title: &str) -> &'html str {
    let found = html
        .split("class=\"texture-title\"")
        .find(|piece| piece.starts_with(&format!(">{title}<")));
    assert!(found.is_some(), "no section {title:?} in {html}");
    found.unwrap_or_default()
}

#[test]
fn each_kit_is_a_section_in_alphabetical_order_between_the_pack_and_the_uploads() {
    let html = html_of(Scene::with(two_kits(), None, Vec::new()));
    let titles: Vec<&str> = html
        .split("class=\"texture-title\">")
        .skip(1)
        .filter_map(|piece| piece.split('<').next())
        .collect();
    assert_eq!(
        titles,
        [
            "Pacote inicial",
            "Masmorra gelada",
            "Navio pirata",
            "Suas texturas"
        ]
    );
}

#[test]
fn each_swatch_of_a_kit_is_labelled_with_the_texture_name() {
    let html = html_of(Scene::with(two_kits(), None, Vec::new()));
    let ice = section(&html, "Masmorra gelada");
    assert!(ice.contains("aria-label=\"Gelo rachado\""), "{ice}");
    assert!(ice.contains("aria-label=\"Neve\""), "{ice}");
    assert!(!ice.contains("aria-label=\"Convés\""), "{ice}");
    let ship = section(&html, "Navio pirata");
    assert!(ship.contains("aria-label=\"Convés\""), "{ship}");
}

#[test]
fn a_kit_with_only_objects_has_no_section() {
    let mut furniture = kit("Móveis", Vec::new());
    furniture.objects.push(KitObject {
        hash: hash('d'),
        name: "Trono".to_owned(),
        group: None,
        size: daidalos_core::document::ObjectSize::new(1.0, 1.0).expect("size in range"),
        light: None,
        blocks_light: false,
        tags: Vec::new(),
    });
    let html = html_of(Scene::with(vec![furniture], None, Vec::new()));
    assert!(!html.contains("Móveis"), "{html}");
}

#[test]
fn without_the_kit_host_the_tab_has_only_the_pack_and_the_uploads() {
    let scene = Scene::with(two_kits(), None, Vec::new());
    let (dom, _) = mounted(
        |props| Unhosted(UnhostedProps { scene: props.scene }),
        scene,
    );
    let html = dioxus_ssr::render(&dom);
    assert_eq!(html.matches("class=\"texture-title\"").count(), 2, "{html}");
    assert!(!html.contains("Masmorra gelada"), "{html}");
}

#[test]
fn clicking_a_kit_swatch_paints_with_its_hash_the_current_scale_and_the_index_color() {
    let scale = TextureScale::new(4.0).expect("scale in range");
    let current = Paint::Texture {
        texture: TextureRef::Upload { hash: hash(SNOW) },
        scale,
        fallback: Color::rgb(1, 2, 3),
        rotation: Rotation::default(),
        offset: TextureOffset::default(),
    };
    let scene = Scene::with(two_kits(), Some(current), Vec::new());
    let chosen = scene.chosen.clone();
    let (mut dom, listeners) = mounted(Hosted, scene);
    mouse(
        &dom,
        "click",
        listeners.with_attr("aria-label", "Gelo rachado"),
    );
    rerender(&mut dom);
    let expected = Paint::Texture {
        texture: TextureRef::Upload { hash: hash(ICE) },
        scale,
        fallback: Color::rgb(0xb9, 0xd8, 0xe2),
        rotation: Rotation::default(),
        offset: TextureOffset::default(),
    };
    assert_eq!(*chosen.borrow(), [expected]);
}

#[test]
fn only_the_swatch_of_the_current_kit_texture_is_pressed() {
    let html = html_of(Scene::with(two_kits(), Some(used(ICE)), Vec::new()));
    assert_eq!(html.matches("aria-pressed=\"true\"").count(), 1, "{html}");
    let pressed = html
        .split("<button")
        .find(|piece| piece.contains("aria-pressed=\"true\""))
        .unwrap_or_default();
    assert!(pressed.contains("aria-label=\"Gelo rachado\""), "{html}");
}

#[test]
fn a_kit_texture_used_by_a_shape_is_not_repeated_in_the_uploads() {
    let html = html_of(Scene::with(two_kits(), Some(used(ICE)), vec![used(DECK)]));
    assert!(!html.contains("aria-label=\"aaaaaaaa\""), "{html}");
    assert!(!html.contains("aria-label=\"cccccccc\""), "{html}");
    let uploads = section(&html, "Suas texturas");
    assert!(uploads.contains("Nenhuma textura importada"), "{uploads}");
}

#[test]
fn a_used_texture_outside_every_kit_stays_in_the_uploads() {
    let html = html_of(Scene::with(two_kits(), Some(used('e')), Vec::new()));
    let uploads = section(&html, "Suas texturas");
    assert!(uploads.contains("aria-label=\"eeeeeeee\""), "{uploads}");
}

#[test]
fn removing_the_kit_brings_its_used_texture_back_to_the_uploads_without_repainting() {
    let scene = Scene::with(two_kits(), Some(used(ICE)), Vec::new());
    let chosen = scene.chosen.clone();
    let (mut dom, listeners) = mounted(Hosted, scene);
    mouse(
        &dom,
        "click",
        listeners.with_attr("aria-label", REMOVE_LABEL),
    );
    rerender(&mut dom);
    let html = dioxus_ssr::render(&dom);
    assert!(!html.contains("Masmorra gelada"), "{html}");
    let uploads = section(&html, "Suas texturas");
    assert!(uploads.contains("aria-label=\"aaaaaaaa\""), "{uploads}");
    assert!(chosen.borrow().is_empty());
}

#[test]
fn a_kit_texture_missing_from_this_computer_is_warned_with_its_kit_name() {
    let html = html_of(Scene::with(two_kits(), Some(used(ICE)), Vec::new()));
    assert!(
        html.contains("A textura “Gelo rachado” não está neste computador."),
        "{html}"
    );
}

#[test]
fn a_file_imported_by_hand_stays_in_the_uploads_even_if_a_kit_has_the_same_image() {
    let mut session = super::super::TextureSession::default();
    session.record(super::super::UploadedTexture {
        hash: hash(ICE),
        name: "gelo.png".to_owned(),
        fallback: Color::rgb(1, 2, 3),
    });
    let listed = session.listed_outside_kits(&[used(SNOW)], &two_kits());
    let names: Vec<&str> = listed.iter().map(|upload| upload.name.as_str()).collect();
    assert_eq!(names, ["gelo.png"]);
}
