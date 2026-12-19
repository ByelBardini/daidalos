use std::cell::RefCell;
use std::rc::Rc;

use daidalos_core::document::ObjectRef;
use dioxus::core::ElementId;
use dioxus::html::{
    PlatformEventData, SerializedFormData, SerializedHtmlEventConverter, set_event_converter,
};

use super::*;
use crate::editor::frame::{ObjectChoice, ObjectsPanel, ObjectsPanelEvent, ObjectsPanelState};
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{Listeners, mount, mouse, rerender, type_text};
use crate::services::ObjectPack;

/// O que o painel emitiu, na ordem.
#[derive(Clone, Default)]
struct Emitted(Rc<RefCell<Vec<ObjectsPanelEvent>>>);

impl PartialEq for Emitted {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[component]
fn Panel(state: ObjectsPanelState, emitted: Emitted) -> Element {
    let events = emitted.0.clone();
    rsx! {
        ObjectsPanel { state, on_event: move |event| events.borrow_mut().push(event) }
    }
}

struct Mounted {
    dom: VirtualDom,
    listeners: Listeners,
    emitted: Emitted,
}

impl Mounted {
    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    fn events(&self) -> Vec<ScatterSetEvent> {
        let events = self.emitted.0.borrow();
        let sets = events.iter().filter_map(|event| match event {
            ObjectsPanelEvent::Sets(event) => Some(event.clone()),
            _ => None,
        });
        sets.collect()
    }

    fn refresh(&mut self) {
        let none = mount(&mut VirtualDom::new(|| rsx! {}));
        let older = std::mem::replace(&mut self.listeners, none);
        self.listeners = rerender(&mut self.dom).and(older);
    }

    fn click(&mut self, action: &str) {
        let target = self.listeners.with_attr("data-action", action);
        mouse(&self.dom, "click", target);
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

    fn choose(&mut self, value: &str) {
        let select = self.listeners.with_attr("id", "scatter-set");
        self.form_event("change", select, value);
    }

    fn type_name(&mut self, text: &str) {
        let field = self.listeners.with_attr("id", "scatter-set-name");
        type_text(&self.dom, field, text);
        self.refresh();
    }

    fn submit(&mut self) {
        let form = self.listeners.with_attr("id", "scatter-set-form");
        self.form_event("submit", form, "");
    }
}

fn marked(count: usize) -> Vec<ObjectRef> {
    let objects = ObjectPack::all().iter().filter_map(ObjectChoice::of_pack);
    objects.map(|choice| choice.asset).take(count).collect()
}

fn mounted(sets: Option<ScatterSetsView>, chosen: usize) -> Mounted {
    let emitted = Emitted::default();
    let state = ObjectsPanelState {
        chosen: marked(chosen),
        sets,
        ..ObjectsPanelState::default()
    };
    let props = PanelProps {
        state,
        emitted: emitted.clone(),
    };
    let mut dom = VirtualDom::new_with_props(Panel, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    let listeners = mount(&mut dom);
    Mounted {
        dom,
        listeners,
        emitted,
    }
}

fn name(text: &str) -> ScatterSetName {
    ScatterSetName::new(text).expect("valid name")
}

fn saved(chosen: Option<&str>, changed: bool) -> ScatterSetsView {
    ScatterSetsView {
        names: vec![name("Floresta"), name("Entulho")],
        chosen: chosen.map(name),
        changed,
        problem: None,
    }
}

fn actions(html: &str) -> Vec<&str> {
    let pieces = html.split("data-action=\"").skip(1);
    pieces.filter_map(|piece| piece.split('"').next()).collect()
}

/// O `<button>` da ação, com os atributos.
fn button<'a>(html: &'a str, action: &str) -> &'a str {
    let attr = format!("data-action=\"{action}\"");
    let found = html.split("<button").find(|piece| piece.contains(&attr));
    let piece = found.expect("the action is drawn");
    piece.split('>').next().expect("the opening tag")
}

#[test]
fn outside_scatter_nothing_about_sets_is_drawn() {
    let html = mounted(None, 1).html();
    assert!(!html.contains("scatter-set"), "{html}");
}

#[test]
fn with_no_saved_set_the_panel_says_so_and_saving_needs_a_marked_object() {
    let html = mounted(Some(ScatterSetsView::default()), 0).html();
    let text = "Nenhum conjunto salvo. Marque objetos e salve para reusar em outros mapas.";
    assert!(html.contains(text), "{html}");
    assert!(!html.contains("<select"), "{html}");
    assert_eq!(actions(&html), vec!["save-new"]);
    assert!(button(&html, "save-new").contains("disabled"), "{html}");
}

#[test]
fn a_marked_object_enables_saving() {
    let html = mounted(Some(ScatterSetsView::default()), 1).html();
    assert!(!button(&html, "save-new").contains("disabled"), "{html}");
    assert!(html.contains("Salvar conjunto…"), "{html}");
}

#[test]
fn without_a_chosen_set_the_only_action_is_saving() {
    let html = mounted(Some(saved(None, false)), 1).html();
    assert!(html.contains("Sem conjunto"), "{html}");
    assert!(html.contains("Entulho"), "{html}");
    assert!(html.contains("Salvar conjunto…"), "{html}");
    assert_eq!(actions(&html), vec!["save-new"]);
}

#[test]
fn an_unchanged_set_offers_new_rename_and_remove() {
    let html = mounted(Some(saved(Some("Floresta"), false)), 1).html();
    assert_eq!(actions(&html), vec!["save-new", "rename", "remove"]);
    assert!(html.contains("Salvar como novo…"), "{html}");
}

#[test]
fn a_changed_set_also_offers_saving_the_changes() {
    let mut panel = mounted(Some(saved(Some("Floresta"), true)), 1);
    let html = panel.html();
    assert_eq!(
        actions(&html),
        vec!["save-changes", "save-new", "rename", "remove"]
    );
    panel.click("save-changes");
    assert_eq!(panel.events(), vec![ScatterSetEvent::SaveChanges]);
}

#[test]
fn with_every_object_unmarked_the_changes_cannot_be_saved() {
    let html = mounted(Some(saved(Some("Floresta"), true)), 0).html();
    assert!(button(&html, "save-changes").contains("disabled"), "{html}");
    assert!(button(&html, "save-new").contains("disabled"), "{html}");
}

#[test]
fn an_unreadable_index_shows_the_error_and_no_action() {
    let view = ScatterSetsView {
        problem: Some(ScatterSetsProblem::Unreadable),
        ..ScatterSetsView::default()
    };
    let html = mounted(Some(view), 1).html();
    let text = "Não deu para ler seus conjuntos. Nada foi apagado.";
    assert!(html.contains(text), "{html}");
    assert_eq!(actions(&html), Vec::<&str>::new());
    assert!(!html.contains("Nenhum conjunto salvo"), "{html}");
}

#[test]
fn a_failed_write_is_announced_and_keeps_the_actions() {
    let view = ScatterSetsView {
        problem: Some(ScatterSetsProblem::NotSaved),
        ..saved(Some("Floresta"), false)
    };
    let html = mounted(Some(view), 1).html();
    let text = "Não deu para guardar o conjunto neste computador.";
    assert!(html.contains(text), "{html}");
    assert_eq!(actions(&html), vec!["save-new", "rename", "remove"]);
}

#[test]
fn choosing_in_the_list_emits_the_name_or_none() {
    let mut panel = mounted(Some(saved(Some("Floresta"), false)), 1);
    panel.choose("Entulho");
    panel.choose("");
    let expected = vec![
        ScatterSetEvent::Pick(Some(name("Entulho"))),
        ScatterSetEvent::Pick(None),
    ];
    assert_eq!(panel.events(), expected);
}

#[test]
fn saving_a_new_name_emits_it_trimmed_and_closes_the_dialog() {
    let mut panel = mounted(Some(saved(None, false)), 3);
    panel.click("save-new");
    let html = panel.html();
    assert!(
        html.contains("3 objetos e os valores da barra de dispersão."),
        "{html}"
    );
    panel.type_name("  Cripta ");
    panel.submit();
    assert_eq!(
        panel.events(),
        vec![ScatterSetEvent::SaveNew(name("Cripta"))]
    );
    assert!(!panel.html().contains("role=\"dialog\""));
}

#[test]
fn a_repeated_name_stays_in_the_dialog_without_an_event() {
    let mut panel = mounted(Some(saved(None, false)), 1);
    panel.click("save-new");
    panel.type_name("FLORESTA");
    panel.submit();
    let html = panel.html();
    assert!(
        html.contains("Já existe um conjunto chamado “Floresta”."),
        "{html}"
    );
    assert!(html.contains("role=\"dialog\""), "{html}");
    assert_eq!(panel.events(), Vec::new());
    panel.type_name("Florestas");
    assert!(!panel.html().contains("Já existe"), "{}", panel.html());
}

#[test]
fn a_blank_name_stays_in_the_dialog_without_an_event() {
    let mut panel = mounted(Some(saved(None, false)), 1);
    panel.click("save-new");
    panel.type_name("   ");
    panel.submit();
    let html = panel.html();
    assert!(html.contains("Use um nome de 1 a 80 caracteres."), "{html}");
    assert_eq!(panel.events(), Vec::new());
}

#[test]
fn more_than_100_marked_objects_are_refused_in_the_dialog() {
    let emitted = Emitted::default();
    let asset = marked(1).remove(0);
    let state = ObjectsPanelState {
        chosen: vec![asset; 101],
        sets: Some(ScatterSetsView::default()),
        ..ObjectsPanelState::default()
    };
    let props = PanelProps {
        state,
        emitted: emitted.clone(),
    };
    let mut dom = VirtualDom::new_with_props(Panel, props);
    dom.provide_root_context(Translator::pt_br().expect("loads"));
    let listeners = mount(&mut dom);
    let mut panel = Mounted {
        dom,
        listeners,
        emitted,
    };
    panel.click("save-new");
    panel.type_name("Tudo");
    panel.submit();
    let html = panel.html();
    assert!(html.contains("Um conjunto leva até 100 objetos."), "{html}");
    assert_eq!(panel.events(), Vec::new());
}

#[test]
fn renaming_starts_from_the_current_name_and_emits_both() {
    let mut panel = mounted(Some(saved(Some("Floresta"), false)), 1);
    panel.click("rename");
    let html = panel.html();
    assert!(html.contains("Renomear conjunto"), "{html}");
    assert!(html.contains("value=\"Floresta\""), "{html}");
    panel.type_name("floresta");
    panel.submit();
    let renamed = ScatterSetEvent::Rename {
        from: name("Floresta"),
        to: name("floresta"),
    };
    assert_eq!(panel.events(), vec![renamed]);
}

#[test]
fn renaming_to_another_sets_name_is_refused() {
    let mut panel = mounted(Some(saved(Some("Floresta"), false)), 1);
    panel.click("rename");
    panel.type_name("entulho");
    panel.submit();
    let html = panel.html();
    assert!(
        html.contains("Já existe um conjunto chamado “Entulho”."),
        "{html}"
    );
    assert_eq!(panel.events(), Vec::new());
}

#[test]
fn removing_asks_in_an_alert_and_only_then_emits() {
    let mut panel = mounted(Some(saved(Some("Floresta"), false)), 1);
    panel.click("remove");
    let html = panel.html();
    assert!(html.contains("role=\"alertdialog\""), "{html}");
    assert!(html.contains("Apagar o conjunto “Floresta”?"), "{html}");
    assert_eq!(panel.events(), Vec::new());
    panel.submit();
    assert_eq!(
        panel.events(),
        vec![ScatterSetEvent::Remove(name("Floresta"))]
    );
    assert!(!panel.html().contains("alertdialog"));
}
