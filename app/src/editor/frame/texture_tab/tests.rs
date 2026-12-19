use std::cell::RefCell;
use std::rc::Rc;

use dioxus::core::ElementId;
use dioxus::html::{
    PlatformEventData, SerializedFormData, SerializedHtmlEventConverter, set_event_converter,
};

use super::import::{ImportControls, ImportPhase};
use super::transform::TextureControl;
use super::*;
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{Listeners, mount, mouse, rerender};
use crate::services::{
    FilePickError, InMemoryTextureStore, PickedTexture, ScriptedFilePicker, TextureFilePicker,
    TextureStoreError,
};
use daidalos_core::texture::TextureImageError;

const PEDRA_LISA: usize = 0;
const PEDRA_MUSGOSA: usize = 1;

/// O que a aba entregou, na ordem.
#[derive(Clone, Default)]
struct Chosen(Rc<RefCell<Vec<Paint>>>);

impl PartialEq for Chosen {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Chosen {
    fn last(&self) -> Option<Paint> {
        self.0.borrow().last().cloned()
    }

    fn count(&self) -> usize {
        self.0.borrow().len()
    }
}

/// Um cache que recusa tudo como grande demais, sem guardar nada.
struct RefusingTextureStore;

impl TextureStore for RefusingTextureStore {
    fn import(&self, _bytes: &[u8]) -> Result<TextureImage, TextureStoreError> {
        Err(TextureImageError::TooLarge {
            width: 4096,
            height: 3072,
        }
        .into())
    }

    fn load(&self, _hash: &ContentHash) -> Result<Option<Vec<u8>>, TextureStoreError> {
        Ok(None)
    }
}

#[component]
fn Tab(paint: Option<Paint>, known: Vec<Paint>, chosen: Chosen) -> Element {
    let picks = chosen.0.clone();
    rsx! {
        TextureTab { paint, known, on_paint: move |picked| picks.borrow_mut().push(picked) }
    }
}

fn mounted(
    paint: Option<Paint>,
    known: Vec<Paint>,
    store: Arc<dyn TextureStore>,
    picker: ScriptedFilePicker,
) -> (VirtualDom, Listeners, Chosen) {
    let chosen = Chosen::default();
    let props = TabProps {
        paint,
        known,
        chosen: chosen.clone(),
    };
    let mut dom = VirtualDom::new_with_props(Tab, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    dom.provide_root_context(store);
    let dialog: Arc<dyn TextureFilePicker> = Arc::new(picker);
    dom.provide_root_context(dialog);
    let listeners = mount(&mut dom);
    (dom, listeners, chosen)
}

fn plain(paint: Option<Paint>) -> (VirtualDom, Listeners, Chosen) {
    let store = Arc::new(InMemoryTextureStore::default());
    mounted(
        paint,
        Vec::new(),
        store,
        ScriptedFilePicker::new(Vec::new()),
    )
}

fn pack_texture(index: usize, scale: f32) -> Paint {
    let texture = &TexturePack::all()[index];
    pack_paint(texture, TextureScale::new(scale).expect("scale in range")).expect("valid id")
}

fn upload_paint(fill: char) -> Paint {
    let hash = ContentHash::from_hex(&fill.to_string().repeat(64)).expect("64 hex digits");
    Paint::Texture {
        texture: TextureRef::Upload { hash },
        scale: TextureScale::DEFAULT,
        fallback: Color::rgb(0x7b, 0x5a, 0x3c),
        rotation: Rotation::default(),
        offset: TextureOffset::default(),
    }
}

fn button<'html>(html: &'html str, label: &str) -> &'html str {
    let found = html
        .split("<button")
        .find(|piece| piece.contains(&format!("aria-label=\"{label}\"")));
    assert!(found.is_some(), "no button labelled {label:?} in {html}");
    found.unwrap_or_default()
}

fn pressed_count(html: &str) -> usize {
    html.matches("aria-pressed=\"true\"").count()
}

/// Um evento de formulário (`input` ou `change`) com `value` no controle.
fn form_event(dom: &VirtualDom, name: &str, target: ElementId, value: &str) {
    set_event_converter(Box::new(SerializedHtmlEventConverter));
    let data = SerializedFormData::new(value.to_owned(), Vec::new());
    let event = PlatformEventData::new(Box::new(data));
    dom.runtime()
        .handle_event(name, Event::new(Rc::new(event), true), target);
}

/// O clique e o render que o segue: a tarefa do diálogo já terminou nele (o
/// `render_immediate` atende a tarefa acordada).
fn click(dom: &mut VirtualDom, listeners: &Listeners, label: &str) -> Listeners {
    mouse(dom, "click", listeners.with_attr("aria-label", label));
    rerender(dom)
}

#[test]
fn pack_grid_lists_the_ten_textures_with_only_the_current_pressed() {
    let (dom, _, _) = plain(Some(pack_texture(PEDRA_LISA, 2.0)));
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("Pacote inicial"), "{html}");
    assert!(html.contains("Suas texturas"), "{html}");
    assert!(html.contains("Importar textura…"), "{html}");
    for texture in TexturePack::all() {
        let name = Translator::pt_br().expect("loads").tr(texture.name_key);
        assert!(button(&html, &name).contains("texture-option"), "{name}");
    }
    assert_eq!(
        html.matches("class=\"texture-option\"").count(),
        10,
        "{html}"
    );
    assert_eq!(pressed_count(&html), 1, "{html}");
    assert!(button(&html, "Pedra lisa").contains("aria-pressed=\"true\""));
}

#[test]
fn clicking_a_pack_texture_emits_it_with_the_current_scale_and_its_fallback() {
    let (mut dom, listeners, chosen) = plain(Some(pack_texture(PEDRA_LISA, 4.0)));
    click(&mut dom, &listeners, "Pedra musgosa");
    assert_eq!(chosen.last(), Some(pack_texture(PEDRA_MUSGOSA, 4.0)));
}

#[test]
fn from_a_solid_color_the_texture_starts_at_the_default_scale() {
    let solid = Paint::Solid(Color::rgb(0x8a, 0x82, 0x73));
    let (mut dom, listeners, chosen) = plain(Some(solid));
    click(&mut dom, &listeners, "Pedra lisa");
    assert_eq!(chosen.last(), Some(pack_texture(PEDRA_LISA, 2.0)));
}

#[test]
fn scale_goes_from_a_quarter_to_eight_cells_and_pluralizes() {
    let (mut dom, listeners, _) = plain(Some(pack_texture(PEDRA_LISA, 2.0)));
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("min=\"0.25\""), "{html}");
    assert!(html.contains("max=\"8\""), "{html}");
    assert!(html.contains("2 células"), "{html}");
    form_event(
        &dom,
        "input",
        listeners.with_attr("aria-label", "Escala"),
        "1",
    );
    rerender(&mut dom);
    assert!(dioxus_ssr::render(&dom).contains("1 célula<"), "singular");
    form_event(
        &dom,
        "input",
        listeners.with_attr("aria-label", "Escala"),
        "0.25",
    );
    rerender(&mut dom);
    assert!(dioxus_ssr::render(&dom).contains("0,25 células"));
}

#[test]
fn scale_emits_only_when_released() {
    let (mut dom, listeners, chosen) = plain(Some(pack_texture(PEDRA_LISA, 2.0)));
    let slider = listeners.with_attr("aria-label", "Escala");
    form_event(&dom, "input", slider, "6");
    rerender(&mut dom);
    assert_eq!(chosen.count(), 0, "dragging only previews");
    form_event(&dom, "change", slider, "6");
    rerender(&mut dom);
    assert_eq!(chosen.last(), Some(pack_texture(PEDRA_LISA, 6.0)));
}

#[test]
fn scale_row_needs_a_texture() {
    let solid = Paint::Solid(Color::rgb(1, 2, 3));
    let (dom, _, _) = plain(Some(solid));
    assert!(!dioxus_ssr::render(&dom).contains("texture-scale"));
    let (dom, _, _) = plain(None);
    assert!(!dioxus_ssr::render(&dom).contains("texture-scale"));
}

#[test]
fn without_uploads_the_hint_with_the_accepted_formats_shows() {
    let (dom, _, _) = plain(None);
    let html = dioxus_ssr::render(&dom);
    assert!(
        html.contains("Nenhuma textura importada. Aceita PNG, WebP e JPG até 4 MB."),
        "{html}"
    );
    assert_eq!(pressed_count(&html), 0, "mixed selection marks nothing");
}

#[test]
fn importing_lists_and_chooses_the_upload() {
    let store = Arc::new(InMemoryTextureStore::default());
    let file = PickedTexture::Picked {
        bytes: TexturePack::all()[PEDRA_LISA].bytes.to_vec(),
        name: "chao-da-taverna.png".to_owned(),
    };
    let picker = ScriptedFilePicker::new(vec![Ok(file)]);
    let (mut dom, listeners, chosen) = mounted(None, Vec::new(), store.clone(), picker);
    click(&mut dom, &listeners, "Importar textura…");
    let html = dioxus_ssr::render(&dom);
    assert!(
        html.contains("aria-label=\"chao-da-taverna.png\""),
        "{html}"
    );
    assert!(!button(&html, "Importar textura…").contains("disabled"));
    assert_eq!(store.len(), 1);
    assert!(matches!(
        chosen.last(),
        Some(Paint::Texture {
            texture: TextureRef::Upload { .. },
            ..
        })
    ));
}

#[test]
fn refused_file_shows_the_alert_and_chooses_nothing() {
    let file = PickedTexture::Picked {
        bytes: vec![1, 2, 3],
        name: "grande.png".to_owned(),
    };
    let picker = ScriptedFilePicker::new(vec![Ok(file)]);
    let (mut dom, listeners, chosen) =
        mounted(None, Vec::new(), Arc::new(RefusingTextureStore), picker);
    click(&mut dom, &listeners, "Importar textura…");
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("role=\"alert\""), "{html}");
    assert!(
        html.contains("A imagem tem 4096 × 3072 px; use até 2048 × 2048 px."),
        "{html}"
    );
    assert_eq!(chosen.count(), 0);
}

#[test]
fn cancelling_the_dialog_changes_nothing() {
    let (mut dom, listeners, chosen) = plain(None);
    click(&mut dom, &listeners, "Importar textura…");
    let html = dioxus_ssr::render(&dom);
    assert!(!html.contains("role=\"alert\""), "{html}");
    assert!(!button(&html, "Importar textura…").contains("disabled"));
    assert_eq!(chosen.count(), 0);
}

#[test]
fn unreadable_file_shows_the_read_alert() {
    let failure = FilePickError {
        path: "C:/x.png".to_owned(),
        reason: "denied".to_owned(),
    };
    let picker = ScriptedFilePicker::new(vec![Err(failure)]);
    let store = Arc::new(InMemoryTextureStore::default());
    let (mut dom, listeners, _) = mounted(None, Vec::new(), store, picker);
    click(&mut dom, &listeners, "Importar textura…");
    let html = dioxus_ssr::render(&dom);
    assert!(
        html.contains("Não foi possível ler o arquivo escolhido."),
        "{html}"
    );
}

#[test]
fn upload_outside_the_cache_warns_with_its_name() {
    let missing = upload_paint('a');
    let (dom, _, _) = plain(Some(missing.clone()));
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("role=\"status\""), "{html}");
    assert!(
        html.contains("A textura “aaaaaaaa” não está neste computador."),
        "{html}"
    );
    assert!(html.contains("a forma usa a cor média") || html.contains("A forma usa a cor média"));
}

#[test]
fn upload_inside_the_cache_does_not_warn() {
    let store = Arc::new(InMemoryTextureStore::default());
    let image = store
        .import(TexturePack::all()[PEDRA_LISA].bytes)
        .expect("valid png");
    let paint = UploadedTexture::imported(&image, "mesa.png").paint(TextureScale::DEFAULT);
    let (dom, _, _) = mounted(
        Some(paint.clone()),
        vec![paint],
        store,
        ScriptedFilePicker::new(Vec::new()),
    );
    let html = dioxus_ssr::render(&dom);
    assert!(!html.contains("não está neste computador"), "{html}");
    assert_eq!(
        pressed_count(&html),
        1,
        "the upload is the chosen one: {html}"
    );
}

#[test]
fn uploads_used_by_the_shapes_are_listed_without_an_import() {
    let used = upload_paint('b');
    let (dom, _, _) = plain(Some(used));
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("aria-label=\"bbbbbbbb\""), "{html}");
    assert!(!html.contains("Nenhuma textura importada"), "{html}");
}

#[test]
fn tab_opens_on_texture_only_for_one_texture() {
    let texture = pack_texture(PEDRA_LISA, 2.0);
    let solid = Paint::Solid(Color::rgb(1, 2, 3));
    assert_eq!(PaintTab::opening(Some(&texture), false), PaintTab::Texture);
    assert_eq!(PaintTab::opening(Some(&texture), true), PaintTab::Color);
    assert_eq!(PaintTab::opening(Some(&solid), false), PaintTab::Color);
    assert_eq!(PaintTab::opening(None, false), PaintTab::Color);
}

#[test]
fn session_replaces_a_reimported_file_and_lists_known_ones_after() {
    let mut session = TextureSession::default();
    let first = UploadedTexture::of_paint(&upload_paint('c')).expect("an upload");
    session.record(first.clone());
    session.record(UploadedTexture {
        name: "novo.png".to_owned(),
        ..first
    });
    let listed = session.listed(&[upload_paint('c'), upload_paint('d')]);
    let names: Vec<&str> = listed.iter().map(|upload| upload.name.as_str()).collect();
    assert_eq!(names, ["novo.png", "dddddddd"]);
    assert_eq!(session.revision, 2);
}

#[test]
fn thumbnail_shows_for_the_pack_and_only_the_color_for_uploads() {
    let pack = paint_background(&pack_texture(PEDRA_LISA, 2.0));
    assert!(
        pack.contains("background-image: url(data:image/png;base64,"),
        "{pack}"
    );
    let upload = paint_background(&upload_paint('a'));
    assert_eq!(upload, "background-color: #7b5a3c");
}

#[test]
fn while_importing_the_button_reads_importing_and_is_disabled() {
    let html = render_controls(ImportPhase::Importing);
    assert!(button(&html, "Importando…").contains("disabled"), "{html}");
}

#[test]
fn idle_button_is_enabled_and_a_failure_shows_the_alert_above_it() {
    let idle = render_controls(ImportPhase::Idle);
    assert!(
        !button(&idle, "Importar textura…").contains("disabled"),
        "{idle}"
    );
    assert!(!idle.contains("role=\"alert\""), "{idle}");
    let failed = render_controls(ImportPhase::Failed("Não deu.".to_owned()));
    assert!(failed.contains("role=\"alert\""), "{failed}");
    assert!(failed.find("Não deu.") < failed.find("<button"), "{failed}");
}

#[component]
fn Controls(phase: ImportPhase) -> Element {
    rsx! { ImportControls { phase, on_start: |()| {} } }
}

fn render_controls(phase: ImportPhase) -> String {
    let mut dom = VirtualDom::new_with_props(Controls, ControlsProps { phase });
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

/// A textura do pacote `index`, girada e deslocada.
fn turned_texture(index: usize, scale: f32) -> Paint {
    let mut paint = pack_texture(index, scale);
    if let Paint::Texture {
        rotation, offset, ..
    } = &mut paint
    {
        *rotation = Rotation::new(45.0).expect("finite");
        *offset = TextureOffset::new(0.5, 1.0).expect("offset in range");
    }
    paint
}

#[test]
fn choosing_another_texture_keeps_the_turn_and_the_offset() {
    let (mut dom, listeners, chosen) = plain(Some(turned_texture(PEDRA_LISA, 3.0)));
    let name = Translator::pt_br()
        .expect("the embedded pt-BR files load")
        .tr(TexturePack::all()[PEDRA_LISA + 1].name_key);
    click(&mut dom, &listeners, &name);
    assert_eq!(chosen.last(), Some(turned_texture(PEDRA_LISA + 1, 3.0)));
}

#[test]
fn changing_the_scale_keeps_the_turn_and_the_offset() {
    let scaled = TextureControl::Scale.applied(&turned_texture(PEDRA_LISA, 3.0), 2.0);
    assert_eq!(scaled, Some(turned_texture(PEDRA_LISA, 2.0)));
}

mod transform;
