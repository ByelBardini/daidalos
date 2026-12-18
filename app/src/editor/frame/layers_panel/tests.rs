use std::cell::RefCell;
use std::rc::Rc;

use dioxus::core::ElementId;
use uuid::Uuid;

use super::*;
use crate::components::key_events::press_key;
use crate::routes::library::fixtures::dom_events::{Listeners, mount, mouse, rerender, type_text};

const TYPE_MENU: &str = "Tipo da nova camada";

fn layer_id(n: u128) -> LayerId {
    LayerId::from_uuid(Uuid::from_u128(n))
}

fn row(n: u128, name: &str, visible: bool, locked: bool) -> LayerRow {
    LayerRow {
        id: layer_id(n),
        name: LayerName::new(name).expect("valid name"),
        kind: LayerKind::Floor,
        visible,
        locked,
    }
}

/// As camadas das telas, de cima para baixo; a do meio é a ativa.
fn crypt_rows() -> Vec<LayerRow> {
    vec![
        row(3, "Água do poço", true, false),
        row(2, "Chão de pedra", true, false),
        row(1, "Rascunho das salas de baixo", false, true),
    ]
}

#[derive(Clone, Default)]
struct EventLog(Rc<RefCell<Vec<LayersPanelEvent>>>);

impl PartialEq for EventLog {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl EventLog {
    fn events(&self) -> Vec<LayersPanelEvent> {
        self.0.borrow().clone()
    }
}

#[component]
fn LoggedPanel(log: EventLog, layers: Vec<LayerRow>, opacity: Option<u8>) -> Element {
    let sink = log.0.clone();
    rsx! {
        LayersPanel {
            layers,
            active: Some(layer_id(2)),
            opacity,
            on_event: move |event| sink.borrow_mut().push(event),
        }
    }
}

fn panel_dom(log: &EventLog, layers: Vec<LayerRow>) -> VirtualDom {
    let props = LoggedPanelProps {
        log: log.clone(),
        layers,
        opacity: Some(80),
    };
    let dom = VirtualDom::new_with_props(LoggedPanel, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    dom
}

fn render(layers: Vec<LayerRow>) -> String {
    let mut dom = panel_dom(&EventLog::default(), layers);
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

fn dispatch(dom: &VirtualDom, name: &str, target: ElementId, data: impl std::any::Any) {
    use dioxus::html::{PlatformEventData, SerializedHtmlEventConverter, set_event_converter};
    set_event_converter(Box::new(SerializedHtmlEventConverter));
    let event = PlatformEventData::new(Box::new(data));
    dom.runtime()
        .handle_event(name, Event::new(Rc::new(event), true), target);
}

/// O `change` do range: o valor ao soltar.
fn change(dom: &VirtualDom, target: ElementId, value: &str) {
    let data = dioxus::html::SerializedFormData::new(value.to_owned(), Vec::new());
    dispatch(dom, "change", target, data);
}

fn blur(dom: &VirtualDom, target: ElementId) {
    dispatch(
        dom,
        "blur",
        target,
        dioxus::html::SerializedFocusData::default(),
    );
}

/// Abre o campo de renomear de "Chão de pedra" e devolve o campo.
fn open_rename(dom: &mut VirtualDom) -> ElementId {
    let listeners = mount(dom);
    let name = listeners.with_attr("title", "Chão de pedra");
    mouse(dom, "dblclick", name);
    let listeners = crate::routes::library::fixtures::dom_events::rerender(dom);
    field_of(&listeners)
}

fn field_of(listeners: &Listeners) -> ElementId {
    listeners.with_attr("id", NAME_FIELD_ID)
}

#[test]
fn rows_come_top_down_with_their_state() {
    let html = render(crypt_rows());
    let name = |text: &str| html.find(&format!("title=\"{text}\">{text}</span>"));
    let water = name("Água do poço").expect("top row");
    let floor = name("Chão de pedra").expect("middle row");
    let draft = name("Rascunho das salas de baixo").expect("bottom row");
    assert!(water < floor && floor < draft, "{html}");
    assert_eq!(html.matches("<li class=\"layer-row").count(), 3, "{html}");
    assert!(
        html.contains("class=\"layer-row layer-row--active\" aria-current=\"true\""),
        "{html}"
    );
    assert!(
        html.contains("class=\"layer-row layer-row--hidden\""),
        "{html}"
    );
    assert!(
        html.contains("aria-label=\"Mostrar “Rascunho das salas de baixo”\""),
        "{html}"
    );
    assert!(
        html.contains("aria-label=\"Destravar “Rascunho das salas de baixo”\""),
        "{html}"
    );
    assert!(
        html.contains("aria-label=\"Apagar a camada “Chão de pedra”\""),
        "{html}"
    );
    assert!(html.contains("title=\"Arraste para reordenar\""), "{html}");
}

#[test]
fn eye_and_lock_of_the_active_row_emit_their_toggle() {
    let log = EventLog::default();
    let mut dom = panel_dom(&log, crypt_rows());
    let listeners = mount(&mut dom);
    let eye = listeners.with_attr("aria-label", "Ocultar “Chão de pedra”");
    let lock = listeners.with_attr("aria-label", "Travar “Chão de pedra”");
    mouse(&dom, "click", eye);
    mouse(&dom, "click", lock);
    assert_eq!(
        log.events(),
        vec![
            LayersPanelEvent::SetVisible(layer_id(2), false),
            LayersPanelEvent::SetLocked(layer_id(2), true),
        ]
    );
}

#[test]
fn click_on_a_name_activates_and_the_title_buttons_choose_a_kind_and_delete() {
    let log = EventLog::default();
    let mut dom = panel_dom(&log, crypt_rows());
    let listeners = mount(&mut dom);
    mouse(&dom, "click", listeners.with_attr("title", "Água do poço"));
    mouse(
        &dom,
        "click",
        listeners.with_attr("aria-label", "Nova camada"),
    );
    let menu = rerender(&mut dom).with_attr("aria-label", TYPE_MENU);
    press_key(&dom, menu, Key::Enter);
    let trash = listeners.with_attr("aria-label", "Apagar a camada “Chão de pedra”");
    mouse(&dom, "click", trash);
    assert_eq!(
        log.events(),
        vec![
            LayersPanelEvent::Activate(layer_id(3)),
            LayersPanelEvent::Create(LayerKind::Floor),
            LayersPanelEvent::Delete(layer_id(2)),
        ]
    );
}

/// Abre o menu do "+" e devolve o `ul` dele.
fn open_kind_menu(dom: &mut VirtualDom) -> ElementId {
    let listeners = mount(dom);
    mouse(
        dom,
        "click",
        listeners.with_attr("aria-label", "Nova camada"),
    );
    rerender(dom).with_attr("aria-label", TYPE_MENU)
}

#[test]
fn the_plus_opens_a_menu_with_the_three_layer_kinds_and_nothing_is_created() {
    let log = EventLog::default();
    let mut dom = panel_dom(&log, crypt_rows());
    open_kind_menu(&mut dom);
    let html = dioxus_ssr::render(&dom);
    let floor = html.find("Camada de chão").expect("floor item");
    let walls = html.find("Camada de paredes").expect("walls item");
    let objects = html.find("Camada de objetos").expect("objects item");
    assert!(floor < walls && walls < objects, "{html}");
    assert_eq!(log.events(), Vec::new());
}

#[test]
fn arrow_down_then_enter_creates_a_walls_layer_and_closes_the_menu() {
    let log = EventLog::default();
    let mut dom = panel_dom(&log, crypt_rows());
    let menu = open_kind_menu(&mut dom);
    press_key(&dom, menu, Key::ArrowDown);
    press_key(&dom, menu, Key::Enter);
    assert_eq!(
        log.events(),
        vec![LayersPanelEvent::Create(LayerKind::Walls)]
    );
    dom.render_immediate_to_vec();
    assert!(!dioxus_ssr::render(&dom).contains("role=\"menu\""));
}

#[test]
fn two_arrows_down_then_enter_creates_an_objects_layer() {
    let log = EventLog::default();
    let mut dom = panel_dom(&log, crypt_rows());
    let menu = open_kind_menu(&mut dom);
    press_key(&dom, menu, Key::ArrowDown);
    press_key(&dom, menu, Key::ArrowDown);
    press_key(&dom, menu, Key::Enter);
    assert_eq!(
        log.events(),
        vec![LayersPanelEvent::Create(LayerKind::Objects)]
    );
}

#[test]
fn escape_closes_the_menu_without_creating() {
    let log = EventLog::default();
    let mut dom = panel_dom(&log, crypt_rows());
    let menu = open_kind_menu(&mut dom);
    press_key(&dom, menu, Key::Escape);
    dom.render_immediate_to_vec();
    assert!(!dioxus_ssr::render(&dom).contains("role=\"menu\""));
    assert_eq!(log.events(), Vec::new());
}

#[test]
fn each_row_shows_its_layer_kind() {
    let mut walls = row(4, "Muros", true, false);
    walls.kind = LayerKind::Walls;
    let mut objects = row(5, "Móveis", true, false);
    objects.kind = LayerKind::Objects;
    let html = render(vec![objects, walls, row(2, "Chão de pedra", true, false)]);
    assert!(html.contains(">Objetos</span>"), "{html}");
    assert!(html.contains("layer-row__kind\" style=\"font-size: 11px; color: var(--color-placeholder)\">Paredes</span>"), "{html}");
    assert!(html.contains(">Chão</span>"), "{html}");
}

#[test]
fn double_click_opens_the_field_with_the_name() {
    let mut dom = panel_dom(&EventLog::default(), crypt_rows());
    open_rename(&mut dom);
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("layer-row--renaming"), "{html}");
    assert!(html.contains("value=\"Chão de pedra\""), "{html}");
    assert!(html.contains("aria-label=\"Nome da camada\""), "{html}");
}

#[test]
fn enter_renames_with_the_trimmed_name() {
    let log = EventLog::default();
    let mut dom = panel_dom(&log, crypt_rows());
    let field = open_rename(&mut dom);
    type_text(&dom, field, "  Poço ");
    press_key(&dom, field, Key::Enter);
    let expected = LayerName::new("Poço").expect("valid");
    assert_eq!(
        log.events(),
        vec![LayersPanelEvent::Rename(layer_id(2), expected)]
    );
    dom.render_immediate_to_vec();
    assert!(!dioxus_ssr::render(&dom).contains("layer-row--renaming"));
}

#[test]
fn enter_on_an_empty_or_same_name_and_escape_emit_nothing() {
    for (typed, key) in [
        ("   ", Key::Enter),
        ("Chão de pedra ", Key::Enter),
        ("Poço", Key::Escape),
    ] {
        let log = EventLog::default();
        let mut dom = panel_dom(&log, crypt_rows());
        let field = open_rename(&mut dom);
        type_text(&dom, field, typed);
        press_key(&dom, field, key.clone());
        assert_eq!(log.events(), Vec::new(), "{typed:?} + {key:?}");
        dom.render_immediate_to_vec();
        assert!(!dioxus_ssr::render(&dom).contains("layer-row--renaming"));
    }
}

#[test]
fn blur_commits_like_enter() {
    let log = EventLog::default();
    let mut dom = panel_dom(&log, crypt_rows());
    let field = open_rename(&mut dom);
    type_text(&dom, field, "Poço");
    blur(&dom, field);
    let expected = LayerName::new("Poço").expect("valid");
    assert_eq!(
        log.events(),
        vec![LayersPanelEvent::Rename(layer_id(2), expected)]
    );
}

#[test]
fn new_layer_name_takes_the_smallest_free_number_from_two() {
    assert_eq!(next_layer_name("Camada", &["Chão", "Camada 2"]), "Camada 3");
    assert_eq!(next_layer_name("Camada", &["Chão"]), "Camada 2");
    assert_eq!(
        next_layer_name("Camada", &["Camada 3", "Camada 1"]),
        "Camada 2"
    );
}

#[test]
fn drop_index_turns_a_top_down_row_into_a_document_index() {
    assert_eq!(drop_index(2, 3), 0);
    assert_eq!(drop_index(0, 3), 2);
    assert_eq!(drop_index(1, 3), 1);
}

#[test]
fn dragging_the_top_row_onto_the_bottom_one_moves_it_to_index_zero() {
    use crate::routes::library::fixtures::dom_events::drag;
    let log = EventLog::default();
    let mut dom = panel_dom(&log, crypt_rows());
    let listeners = mount(&mut dom);
    let rows = listeners.of("drop");
    assert_eq!(rows.len(), 3);
    let starts = listeners.of("dragstart");
    // A ordem de criação dos ouvintes segue a das linhas.
    drag(&dom, "dragstart", starts[0]);
    drag(&dom, "drop", rows[2]);
    assert_eq!(
        log.events(),
        vec![LayersPanelEvent::Move {
            id: layer_id(3),
            to_index: 0,
        }]
    );
}

#[test]
fn dropping_a_row_on_itself_moves_nothing() {
    use crate::routes::library::fixtures::dom_events::drag;
    let log = EventLog::default();
    let mut dom = panel_dom(&log, crypt_rows());
    let listeners = mount(&mut dom);
    let starts = listeners.of("dragstart");
    drag(&dom, "dragstart", starts[1]);
    drag(&dom, "drop", listeners.of("drop")[1]);
    assert_eq!(log.events(), Vec::new());
}

#[test]
fn opacity_shows_the_percent_and_commits_on_change() {
    let log = EventLog::default();
    let mut dom = panel_dom(&log, crypt_rows());
    let listeners = mount(&mut dom);
    let html = dioxus_ssr::render(&dom);
    assert!(
        html.contains("<span class=\"slider__value mono\">80 %</span>"),
        "{html}"
    );
    assert!(
        html.contains("aria-label=\"Opacidade da camada “Chão de pedra”\""),
        "{html}"
    );
    let slider = listeners.of("change")[0];
    type_text(&dom, slider, "55");
    assert_eq!(log.events(), Vec::new(), "input alone emits nothing");
    change(&dom, slider, "40");
    let expected = Opacity::new(0.4).expect("in range");
    assert_eq!(
        log.events(),
        vec![LayersPanelEvent::SetOpacity(layer_id(2), expected)]
    );
}

#[test]
fn without_layers_the_panel_asks_for_one_and_has_no_trash() {
    let html = render(Vec::new());
    assert!(html.contains("Nenhuma camada."), "{html}");
    assert!(html.contains("Crie uma camada para desenhar."), "{html}");
    assert!(!html.contains("Apagar a camada"), "{html}");
    assert!(
        !html.contains("aria-label=\"Nova camada\" disabled"),
        "{html}"
    );
    assert!(!html.contains("layer-opacity"), "{html}");
}

#[test]
fn percent_parsing_refuses_out_of_range() {
    assert_eq!(parse_percent("40"), Some(40));
    assert_eq!(parse_percent("101"), None);
    assert_eq!(parse_percent("x"), None);
}

#[test]
fn new_layer_menu_is_anchored_to_the_right_so_it_stays_inside_the_window() {
    // Regressão: sem âncora, o menu crescia para fora da borda direita.
    let theme = include_str!("../../../../assets/theme.css").replace('\r', "");
    assert!(theme.contains(".layers-new .menu {\n  top: 100%;\n  right: 0;\n}"));
}

#[test]
fn new_layer_menu_does_not_inherit_the_uppercase_of_the_panel_title() {
    let theme = include_str!("../../../../assets/theme.css").replace('\r', "");
    assert!(theme.contains("letter-spacing: normal;\n  text-transform: none;\n}"));
}

#[test]
fn a_lighting_layer_row_is_labelled_iluminacao() {
    let mut lights = row(1, "Tochas", true, false);
    lights.kind = LayerKind::Lighting;
    let html = render(vec![lights]);
    assert!(html.contains(">Iluminação<"), "{html}");
}

#[test]
fn a_notes_layer_row_is_labelled_so_do_mestre() {
    let mut notes = row(1, "Lembretes", true, false);
    notes.kind = LayerKind::Notes;
    let html = render(vec![notes]);
    assert!(html.contains(">Só do mestre</span>"), "{html}");
}
