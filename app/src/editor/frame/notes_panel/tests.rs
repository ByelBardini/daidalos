use std::cell::RefCell;
use std::rc::Rc;

use daidalos_core::document::{Color, LayerId, NoteId};
use uuid::Uuid;

use super::*;
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{Listeners, drag, mount, mouse};

type Events = Rc<RefCell<Vec<NotesPanelEvent>>>;

fn note_id(number: u128) -> NoteId {
    NoteId::from_uuid(Uuid::from_u128(number))
}

fn other_layer() -> LayerId {
    LayerId::from_uuid(Uuid::from_u128(900))
}

fn row(number: usize, layer: LayerId, index: usize, line: Option<&str>) -> NoteRow {
    NoteRow {
        id: note_id(u128::try_from(number).expect("small")),
        layer,
        index,
        number,
        color: Color::rgb(0xd9, 0x57, 0x3b),
        line: line.map(str::to_owned),
        movable: true,
        selected: false,
    }
}

/// Três notas na 5ª camada e uma, sem texto, em outra.
fn four_rows() -> Vec<NoteRow> {
    vec![
        row(1, LayerId::FIFTH, 0, Some("Fosso")),
        row(2, LayerId::FIFTH, 1, Some("Cofre")),
        row(3, LayerId::FIFTH, 2, Some("Chave")),
        row(4, other_layer(), 0, None),
    ]
}

#[derive(Props, Clone)]
struct HostProps {
    rows: Vec<NoteRow>,
    events: Events,
}

impl PartialEq for HostProps {
    fn eq(&self, other: &Self) -> bool {
        self.rows == other.rows
    }
}

fn host(props: HostProps) -> Element {
    let events = props.events.clone();
    rsx! {
        NotesPanel { rows: props.rows, on_event: move |event| events.borrow_mut().push(event) }
    }
}

fn panel(rows: Vec<NoteRow>) -> (VirtualDom, Listeners, Events) {
    let events = Events::default();
    let props = HostProps {
        rows,
        events: events.clone(),
    };
    let mut dom = VirtualDom::new_with_props(host, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    let listeners = mount(&mut dom);
    (dom, listeners, events)
}

fn html(rows: Vec<NoteRow>) -> String {
    dioxus_ssr::render(&panel(rows).0)
}

/// Arrasta a linha `from` e solta sobre a `to` (0 = a de cima).
fn dragged(rows: Vec<NoteRow>, from: usize, to: usize) -> Vec<NotesPanelEvent> {
    let (dom, listeners, events) = panel(rows);
    drag(&dom, "dragstart", listeners.of("dragstart")[from]);
    drag(&dom, "drop", listeners.of("drop")[to]);
    events.take()
}

#[test]
fn four_notes_are_four_numbered_rows_in_order() {
    let html = html(four_rows());
    assert_eq!(html.matches("<li").count(), 4, "{html}");
    let found: Vec<usize> = ["Fosso", "Cofre", "Chave", "Sem texto"]
        .iter()
        .map(|text| html.find(text).expect("the line is shown"))
        .collect();
    assert!(found.is_sorted(), "{html}");
    assert!(html.contains("aria-label=\"Notas do mapa\""), "{html}");
    assert!(html.contains("background: #d9573b\">4</span>"), "{html}");
}

#[test]
fn a_note_without_text_says_so_in_the_placeholder_style() {
    let html = html(vec![row(1, LayerId::FIFTH, 0, None)]);
    assert!(
        html.contains("notes-row__text notes-row__text--empty\">Sem texto<"),
        "{html}"
    );
}

#[test]
fn the_selected_row_is_the_current_one() {
    let mut rows = four_rows();
    rows[1].selected = true;
    let html = html(rows);
    assert_eq!(html.matches("aria-current=\"true\"").count(), 1, "{html}");
}

#[test]
fn without_notes_the_section_explains_the_tool() {
    let html = html(Vec::new());
    assert!(html.contains("Nenhuma nota neste mapa."), "{html}");
    let how = "Escolha a ferramenta Nota (N) e clique onde quer deixar o lembrete.";
    assert!(html.contains(how), "{html}");
    assert!(!html.contains("<ul"), "{html}");
}

// O `button` é o que dá o Enter; a linha inteira é ele.
#[test]
fn a_click_on_the_row_button_asks_to_open_the_note() {
    let (dom, listeners, events) = panel(four_rows());
    mouse(&dom, "click", listeners.of("click")[2]);
    assert_eq!(events.take(), [NotesPanelEvent::Open(note_id(3))]);
}

#[test]
fn dragging_the_third_row_onto_the_first_moves_it_to_the_top_of_the_layer() {
    let asked = NotesPanelEvent::Move {
        layer: LayerId::FIFTH,
        id: note_id(3),
        to_index: 0,
    };
    assert_eq!(dragged(four_rows(), 2, 0), [asked]);
}

#[test]
fn dropping_on_a_note_of_another_layer_asks_nothing() {
    assert_eq!(dragged(four_rows(), 2, 3), []);
}

#[test]
fn dropping_a_row_on_itself_asks_nothing() {
    assert_eq!(dragged(four_rows(), 1, 1), []);
}

#[test]
fn a_row_that_does_not_move_is_not_draggable_and_asks_nothing() {
    let mut rows = four_rows();
    for row in &mut rows {
        row.movable = false;
    }
    assert!(!html(rows.clone()).contains("draggable=\"true\""));
    assert_eq!(dragged(rows, 2, 0), []);
}
