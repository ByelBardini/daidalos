use std::cell::RefCell;
use std::rc::Rc;

use dioxus::html::Modifiers;

use super::*;
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{mount, mouse, press_with, rerender, type_text};

const SAVE: &str = "primary-button primary-button--inline";

fn name(text: &str) -> TagName {
    TagName::new(text).expect("valid")
}

fn choice(text: &str, count: u32) -> TagChoice {
    TagChoice {
        name: name(text),
        count,
    }
}

fn session_tags() -> Vec<TagChoice> {
    vec![
        choice("sessão 14", 2),
        choice("sessão 15", 0),
        choice("masmorra", 11),
    ]
}

fn numbered(total: u32) -> Vec<TagChoice> {
    (1..=total).map(|n| choice(&format!("t{n}"), 1)).collect()
}

fn first_twenty(tags: &[TagChoice]) -> Vec<TagName> {
    tags.iter().take(20).map(|tag| tag.name.clone()).collect()
}

#[derive(Clone, Default)]
struct SaveLog(Rc<RefCell<Vec<Vec<TagName>>>>);

impl SaveLog {
    fn first(&self) -> Vec<String> {
        let saved = self.0.borrow();
        saved[0].iter().map(|tag| tag.as_str().to_owned()).collect()
    }
}

impl PartialEq for SaveLog {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[component]
fn DialogUnderTest(tags: Vec<TagChoice>, marked: Vec<TagName>, log: SaveLog) -> Element {
    let saved = log.0.clone();
    rsx! {
        TagsDialog {
            title: "Tags de “Toco”",
            tags,
            marked,
            on_save: move |names| saved.borrow_mut().push(names),
            on_close: |()| {},
        }
    }
}

fn dialog_dom(tags: Vec<TagChoice>, marked: Vec<TagName>, log: &SaveLog) -> VirtualDom {
    let props = DialogUnderTestProps {
        tags,
        marked,
        log: log.clone(),
    };
    let dom = VirtualDom::new_with_props(DialogUnderTest, props);
    dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
    dom
}

fn first_render(tags: Vec<TagChoice>, marked: Vec<TagName>) -> String {
    let mut dom = dialog_dom(tags, marked, &SaveLog::default());
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

#[test]
fn the_title_is_the_one_given() {
    let html = first_render(session_tags(), Vec::new());
    assert!(html.contains("Tags de “Toco”"), "{html}");
}

#[test]
fn a_marked_tag_missing_from_the_list_shows_checked_with_one_use() {
    let html = first_render(vec![choice("ruína", 6)], vec![name("pântano")]);
    assert!(html.contains("pântano"), "{html}");
    assert!(
        html.contains("<span class=\"tag-option__count\">1</span>"),
        "{html}"
    );
    assert!(html.contains("1 de 20 tags neste mapa."), "{html}");
}

#[test]
fn a_mark_in_another_case_checks_the_listed_tag_without_repeating_it() {
    let html = first_render(vec![choice("floresta", 14)], vec![name("FLORESTA")]);
    assert_eq!(html.matches("class=\"tag-option\"").count(), 1, "{html}");
    assert!(html.contains("data-checked=\"true\""), "{html}");
}

#[test]
fn saving_returns_the_marked_names_in_list_order() {
    let log = SaveLog::default();
    let marked = vec![name("pântano"), name("masmorra"), name("sessão 14")];
    let mut dom = dialog_dom(session_tags(), marked, &log);
    let listeners = mount(&mut dom);
    mouse(&dom, "click", listeners.with_attr("class", SAVE));
    assert_eq!(log.first(), ["sessão 14", "masmorra", "pântano"]);
}

#[test]
fn typing_a_new_name_filters_offers_to_create_it_and_enter_creates_it_checked() {
    let log = SaveLog::default();
    let mut dom = dialog_dom(session_tags(), vec![name("sessão 14")], &log);
    let listeners = mount(&mut dom);
    let field = listeners.with_attr("value", "");
    type_text(&dom, field, "ses");
    rerender(&mut dom);
    let html = dioxus_ssr::render(&dom);
    assert!(
        html.contains("Enter cria a tag <strong>“ses”</strong>"),
        "{html}"
    );
    assert!(
        html.contains("sessão 15") && !html.contains("masmorra"),
        "{html}"
    );
    press_with(&dom, field, Key::Enter, Modifiers::empty());
    rerender(&mut dom);
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("2 de 20 tags neste mapa."), "{html}");
    mouse(&dom, "click", listeners.with_attr("class", SAVE));
    assert_eq!(log.first(), ["sessão 14", "ses"]);
}

#[test]
fn an_existing_name_in_another_case_is_not_offered() {
    let picker = TagPicker::new(&session_tags(), &[]);
    assert_eq!(picker.creatable("SESSÃO 14"), None);
    assert_eq!(picker.creatable("   "), None);
    assert_eq!(
        picker.creatable("ses").map(|tag| tag.folded()),
        Some("ses".to_owned())
    );
}

#[test]
fn at_twenty_tags_the_unchecked_boxes_lock() {
    let tags = numbered(21);
    let marked = first_twenty(&tags);
    let html = first_render(tags, marked);
    assert!(html.contains("20 de 20 tags neste mapa."), "{html}");
    assert_eq!(html.matches(" disabled").count(), 1, "{html}");
    assert!(!html.contains("tag-create"), "{html}");
}

#[test]
fn checking_past_the_limit_or_creating_there_does_nothing() {
    let tags = numbered(21);
    let mut picker = TagPicker::new(&tags, &first_twenty(&tags));
    picker.toggle("t21", true);
    picker.create(name("nova"));
    assert_eq!(picker.checked_count(), 20);
    picker.toggle("t1", false);
    picker.toggle("t21", true);
    assert_eq!(picker.checked_count(), 20);
    assert!(picker.chosen().iter().any(|tag| tag.as_str() == "t21"));
}
