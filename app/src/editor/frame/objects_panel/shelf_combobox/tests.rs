use std::cell::RefCell;
use std::rc::Rc;

use dioxus::html::{Key, Modifiers};

use super::*;
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{
    Listeners, mount, mouse, press_with, rerender, type_text,
};
use crate::services::ObjectTheme;

#[derive(Clone, Default)]
struct Picked(Rc<RefCell<Vec<Shelf>>>);

impl PartialEq for Picked {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[component]
fn Harness(picked: Picked) -> Element {
    rsx! {
        ShelfCombobox {
            open: Shelf::Theme(ObjectTheme::Nature),
            kits: vec!["Masmorra gelada".to_owned(), "Navio pirata".to_owned(), "Sertão".to_owned()],
            on_pick: move |shelf| picked.0.borrow_mut().push(shelf),
        }
    }
}

struct Mounted {
    dom: VirtualDom,
    listeners: Listeners,
    picked: Picked,
}

impl Mounted {
    fn new() -> Self {
        let picked = Picked::default();
        let props = HarnessProps {
            picked: picked.clone(),
        };
        let mut dom = VirtualDom::new_with_props(Harness, props);
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        let listeners = mount(&mut dom);
        Self {
            dom,
            listeners,
            picked,
        }
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    fn refresh(&mut self) {
        let newer = rerender(&mut self.dom);
        let older = std::mem::replace(&mut self.listeners, mount(&mut VirtualDom::new(|| rsx! {})));
        self.listeners = newer.and(older);
    }

    fn click(&mut self, attr: &str, value: &str) {
        mouse(&self.dom, "click", self.listeners.with_attr(attr, value));
        self.refresh();
    }

    fn open(mut self) -> Self {
        self.click("aria-label", "Tema");
        self
    }

    fn typing(mut self, text: &str) -> Self {
        type_text(
            &self.dom,
            self.listeners.with_attr("aria-label", "Tema"),
            text,
        );
        self.refresh();
        self
    }

    fn press(mut self, key: Key) -> Self {
        let field = self.listeners.with_attr("aria-label", "Tema");
        press_with(&self.dom, field, key, Modifiers::empty());
        self.refresh();
        self
    }

    fn picked(&self) -> Vec<Shelf> {
        self.picked.0.borrow().clone()
    }

    fn assert_closed(&self) {
        let html = self.html();
        assert!(html.contains("aria-expanded=\"false\""), "{html}");
        assert!(!html.contains("role=\"listbox\""), "{html}");
    }
}

#[test]
fn closed_it_shows_the_open_shelf_and_no_list() {
    let combo = Mounted::new();
    combo.assert_closed();
    assert!(
        combo.html().contains("value=\"Natureza\""),
        "{}",
        combo.html()
    );
}

#[test]
fn a_click_lists_themes_then_kits_then_your_objects() {
    let html = Mounted::new().open().html();
    let at = |text: &str| html.find(text).expect(text);
    assert!(at(">Cidade e porto<") < at(">Kits<"));
    assert!(at(">Kits<") < at(">Masmorra gelada<"));
    assert!(at(">Sertão<") < at(">Seus objetos<"));
}

#[test]
fn typing_keeps_only_the_kits_with_that_name() {
    let html = Mounted::new().open().typing("pirat").html();
    assert!(html.contains(">Navio pirata<"), "{html}");
    for absent in [
        ">Masmorra gelada<",
        ">Sertão<",
        ">Natureza<",
        ">Seus objetos<",
    ] {
        assert!(!html.contains(absent), "{absent}: {html}");
    }
}

#[test]
fn the_search_ignores_accents_and_case() {
    let html = Mounted::new().open().typing("SERTAO").html();
    assert!(html.contains(">Sertão<"), "{html}");
}

#[test]
fn without_a_kit_in_the_results_there_is_no_kits_heading() {
    let html = Mounted::new().open().typing("natur").html();
    assert!(!html.contains(">Kits<"), "{html}");
}

#[test]
fn nothing_found_says_so() {
    let html = Mounted::new().open().typing("xyzzy").html();
    assert!(html.contains("Nenhum tema ou kit com esse nome."), "{html}");
}

#[test]
fn clicking_an_option_picks_it_and_closes() {
    let mut combo = Mounted::new().open();
    combo.click("data-value", "kit:Navio pirata");
    assert_eq!(combo.picked(), vec![Shelf::Kit("Navio pirata".to_owned())]);
    combo.assert_closed();
}

#[test]
fn enter_picks_the_first_result() {
    let combo = Mounted::new().open().typing("gelada").press(Key::Enter);
    assert_eq!(
        combo.picked(),
        vec![Shelf::Kit("Masmorra gelada".to_owned())]
    );
    combo.assert_closed();
}

#[test]
fn it_opens_on_the_current_shelf_and_the_arrows_walk_from_there() {
    let combo = Mounted::new()
        .open()
        .press(Key::ArrowDown)
        .press(Key::Enter);
    assert_eq!(combo.picked(), vec![Shelf::Theme(ObjectTheme::Camp)]);
}

#[test]
fn arrow_up_wraps_to_the_last_option() {
    let combo = Mounted::new()
        .open()
        .typing("a")
        .typing("")
        .press(Key::ArrowUp);
    assert_eq!(combo.press(Key::Enter).picked(), vec![Shelf::Uploads]);
}

#[test]
fn enter_without_results_picks_nothing() {
    let combo = Mounted::new().open().typing("xyzzy").press(Key::Enter);
    assert_eq!(combo.picked(), Vec::new());
}

#[test]
fn escape_closes_without_picking() {
    let combo = Mounted::new().open().typing("pirat").press(Key::Escape);
    assert_eq!(combo.picked(), Vec::new());
    combo.assert_closed();
}

#[test]
fn clicking_the_field_again_closes() {
    let mut combo = Mounted::new().open();
    let field = combo.listeners.with_attr("aria-label", "Tema");
    mouse(&combo.dom, "click", field);
    combo.refresh();
    combo.assert_closed();
}

#[test]
fn arrow_down_opens_a_closed_combobox() {
    let html = Mounted::new().press(Key::ArrowDown).html();
    assert!(html.contains("role=\"listbox\""), "{html}");
}

/// Regressão: abrir o combobox puxava o painel inteiro para cima.
#[test]
fn revealing_the_active_option_scrolls_only_the_list() {
    let script = reveal_script(3);
    assert!(script.contains("objects-shelf-list-3"), "{script}");
    assert!(script.contains("list.scrollTop ="), "{script}");
    for forbidden in ["scrollIntoView", "scrollTo(", "window.scroll"] {
        assert!(!script.contains(forbidden), "{forbidden}: {script}");
    }
}
