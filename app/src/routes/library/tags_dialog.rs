//! "Tags…" de um mapa: o campo que filtra ou cria, as tags com a contagem e a
//! trava na 20ª (o server recusaria a 21ª com 400).

use daidalos_api::library::MapId;
use daidalos_api::maps::TagRef;
use daidalos_api::tags::TagSummary;
use daidalos_core::library::{MAX_TAGS_PER_MAP, TagName};
use dioxus::prelude::*;

use crate::components::{CheckboxField, Dialog, PrimaryButton, PrimaryButtonKind, SecondaryButton};
use crate::i18n::{MessageArg, use_translator};

/// As tags que o mapa passa a ter (as novas são criadas pelo nome).
///
/// # Examples
///
/// ```
/// use daidalos_api::library::MapId;
/// use daidalos_app::routes::library::SetTagsRequest;
/// use daidalos_core::library::TagName;
///
/// let request = SetTagsRequest { map: MapId::new("cripta"), names: vec![TagName::new("ses")?] };
/// assert_eq!(request.names.len(), 1);
/// # Ok::<(), daidalos_core::library::TagNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetTagsRequest {
    /// O mapa marcado.
    pub map: MapId,
    /// Os nomes marcados, na ordem da lista.
    pub names: Vec<TagName>,
}

/// Uma linha da lista: a tag, quantos mapas a usam e se está marcada.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TagOption {
    name: TagName,
    count: u32,
    checked: bool,
}

/// As tags do diálogo e o que está marcado. A identidade é o `folded`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct TagPicker {
    options: Vec<TagOption>,
}

/// O texto do campo como chave de busca: vazio casa com tudo; texto que não
/// cabe numa tag não casa com nada.
fn filter_key(filter: &str) -> Option<String> {
    if filter.trim().is_empty() {
        return Some(String::new());
    }
    TagName::new(filter).ok().map(|name| name.folded())
}

impl TagPicker {
    fn new(all: &[TagSummary], marked: &[TagRef]) -> Self {
        let mut options: Vec<TagOption> = all
            .iter()
            .map(|tag| TagOption {
                name: tag.name.clone(),
                count: tag.map_count,
                checked: marked.iter().any(|mark| mark.id == tag.id),
            })
            .collect();
        let missing = marked
            .iter()
            .filter(|mark| all.iter().all(|tag| tag.id != mark.id));
        options.extend(missing.map(|mark| TagOption {
            name: mark.name.clone(),
            count: 1,
            checked: true,
        }));
        Self { options }
    }

    fn checked_count(&self) -> usize {
        self.options.iter().filter(|option| option.checked).count()
    }

    fn at_limit(&self) -> bool {
        self.checked_count() >= MAX_TAGS_PER_MAP
    }

    fn visible(&self, filter: &str) -> Vec<TagOption> {
        let Some(key) = filter_key(filter) else {
            return Vec::new();
        };
        self.options
            .iter()
            .filter(|option| option.name.folded().contains(&key))
            .cloned()
            .collect()
    }

    /// A tag que Enter criaria: o texto é nome válido e nenhuma tem o mesmo `folded`.
    fn creatable(&self, filter: &str) -> Option<TagName> {
        let name = TagName::new(filter).ok()?;
        let folded = name.folded();
        let exists = self
            .options
            .iter()
            .any(|option| option.name.folded() == folded);
        (!exists).then_some(name)
    }

    /// Marca ou desmarca; marcar além da 20ª não faz nada.
    fn toggle(&mut self, folded: &str, checked: bool) {
        let locked = checked && self.at_limit();
        let Some(option) = self
            .options
            .iter_mut()
            .find(|option| option.name.folded() == folded)
        else {
            return;
        };
        if !locked {
            option.checked = checked;
        }
    }

    /// Cria a tag já marcada, se ainda cabe.
    fn create(&mut self, name: TagName) {
        if !self.at_limit() {
            self.options.push(TagOption {
                name,
                count: 0,
                checked: true,
            });
        }
    }

    fn chosen(&self) -> Vec<TagName> {
        let checked = self.options.iter().filter(|option| option.checked);
        checked.map(|option| option.name.clone()).collect()
    }
}

/// O diálogo das tags de `map_name`: `on_save` recebe os nomes marcados.
#[component]
pub(super) fn TagsDialog(
    map_name: String,
    tags: Vec<TagSummary>,
    marked: Vec<TagRef>,
    on_save: EventHandler<Vec<TagName>>,
    on_close: EventHandler<()>,
) -> Element {
    let translator = use_translator();
    let mut picker = use_signal(|| TagPicker::new(&tags, &marked));
    let mut filter = use_signal(String::new);
    let creatable = picker.read().creatable(&filter.read());
    let visible = picker.read().visible(&filter.read());
    let locked = picker.read().at_limit();
    let count = u32::try_from(picker.read().checked_count()).unwrap_or(u32::MAX);
    let max = u32::try_from(MAX_TAGS_PER_MAP).unwrap_or(u32::MAX);
    let title = translator.tr_with(
        "library-tags-title",
        &[("name", MessageArg::from(map_name.as_str()))],
    );
    let counter = [
        ("count", MessageArg::from(count)),
        ("max", MessageArg::from(max)),
    ];
    rsx! {
        Dialog { title_id: "tags-title", title, on_close,
            div { class: "form-field",
                label { class: "form-field__label", r#for: "tag-filter", {translator.tr("library-tags-filter")} }
                input {
                    class: "text-input",
                    id: "tag-filter",
                    autocomplete: "off",
                    value: filter(),
                    oninput: move |event: FormEvent| filter.set(event.value()),
                    onkeydown: move |event: KeyboardEvent| {
                        if event.key() != Key::Enter {
                            return;
                        }
                        event.prevent_default();
                        let created = picker.read().creatable(&filter.read());
                        if let Some(name) = created {
                            picker.write().create(name);
                            filter.set(String::new());
                        }
                    },
                }
            }
            if let Some(name) = creatable.filter(|_| !locked) {
                p { class: "tag-create",
                    {translator.tr("library-tags-create")}
                    " "
                    strong { {translator.tr_with("library-tags-create-name", &[("name", MessageArg::from(name.as_str()))])} }
                }
            }
            ul { class: "tag-picker",
                for option in visible {
                    li { key: "{option.name.folded()}", class: "tag-option",
                        CheckboxField {
                            checked: option.checked,
                            disabled: locked && !option.checked,
                            label: option.name.as_str().to_owned(),
                            onchange: move |checked: bool| picker.write().toggle(&option.name.folded(), checked),
                        }
                        span { class: "tag-option__count", "{option.count}" }
                    }
                }
            }
            p { class: "dialog__text", {translator.tr_with("library-tags-count", &counter)} }
            div { class: "dialog__actions",
                SecondaryButton {
                    label: translator.tr("library-cancel"),
                    onclick: move |_| on_close.call(()),
                }
                PrimaryButton {
                    label: translator.tr("library-tags-submit"),
                    kind: PrimaryButtonKind::Button,
                    inline: true,
                    onclick: move |_| on_save.call(picker.read().chosen()),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use daidalos_api::library::TagId;

    use super::*;
    use crate::i18n::Translator;
    use dioxus::html::Modifiers;

    use crate::routes::library::fixtures::dom_events::{
        mount, mouse, press_with, rerender, type_text,
    };
    use crate::routes::library::fixtures::tag_ref;

    fn summary(name: &str, maps: u32) -> TagSummary {
        TagSummary {
            id: TagId::new(name),
            name: TagName::new(name).expect("valid"),
            map_count: maps,
        }
    }

    fn session_tags() -> Vec<TagSummary> {
        vec![
            summary("sessão 14", 2),
            summary("sessão 15", 0),
            summary("masmorra", 11),
        ]
    }

    #[derive(Clone, Default)]
    struct SaveLog(Rc<RefCell<Vec<Vec<TagName>>>>);

    impl PartialEq for SaveLog {
        fn eq(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.0, &other.0)
        }
    }

    #[component]
    fn TagsUnderTest(tags: Vec<TagSummary>, marked: Vec<TagRef>, log: SaveLog) -> Element {
        let saved = log.0.clone();
        rsx! {
            TagsDialog {
                map_name: "Cripta do Rei Afogado — térreo",
                tags,
                marked,
                on_save: move |names| saved.borrow_mut().push(names),
                on_close: |()| {},
            }
        }
    }

    fn tags_dom(tags: Vec<TagSummary>, marked: Vec<TagRef>, log: &SaveLog) -> VirtualDom {
        let props = TagsUnderTestProps {
            tags,
            marked,
            log: log.clone(),
        };
        let dom = VirtualDom::new_with_props(TagsUnderTest, props);
        dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
        dom
    }

    #[test]
    fn typing_a_new_name_offers_to_create_it_and_enter_creates_it_checked() {
        let log = SaveLog::default();
        let mut dom = tags_dom(session_tags(), vec![tag_ref("sessão 14")], &log);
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
        let save = listeners.with_attr("class", "primary-button primary-button--inline");
        mouse(&dom, "click", save);
        let names: Vec<String> = log.0.borrow()[0]
            .iter()
            .map(|name| name.as_str().to_owned())
            .collect();
        assert_eq!(names, vec!["sessão 14", "ses"]);
    }

    #[test]
    fn an_existing_name_in_another_case_is_not_offered() {
        let picker = TagPicker::new(&session_tags(), &[]);
        assert_eq!(picker.creatable("SESSÃO 14"), None);
        assert_eq!(picker.creatable("   "), None);
        assert_eq!(
            picker.creatable("ses").map(|name| name.folded()),
            Some("ses".to_owned())
        );
    }

    #[test]
    fn at_twenty_tags_the_unchecked_boxes_lock() {
        let mut tags: Vec<TagSummary> = (1..=21).map(|n| summary(&format!("tag {n}"), 1)).collect();
        tags.sort_by_key(|tag| tag.name.as_str().to_owned());
        let marked: Vec<TagRef> = tags
            .iter()
            .take(20)
            .map(|tag| tag_ref(tag.name.as_str()))
            .collect();
        let mut dom = tags_dom(tags, marked, &SaveLog::default());
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("20 de 20 tags neste mapa."), "{html}");
        assert_eq!(html.matches(" disabled").count(), 1, "{html}");
        assert!(!html.contains("tag-create"), "{html}");
    }

    #[test]
    fn checking_past_the_limit_or_creating_there_does_nothing() {
        let tags: Vec<TagSummary> = (1..=21).map(|n| summary(&format!("t{n}"), 1)).collect();
        let marked: Vec<TagRef> = tags
            .iter()
            .take(20)
            .map(|tag| tag_ref(tag.name.as_str()))
            .collect();
        let mut picker = TagPicker::new(&tags, &marked);
        picker.toggle("t21", true);
        picker.create(TagName::new("nova").expect("valid"));
        assert_eq!(picker.checked_count(), 20);
        picker.toggle("t1", false);
        picker.toggle("t21", true);
        assert_eq!(picker.checked_count(), 20);
        assert!(picker.chosen().iter().any(|name| name.as_str() == "t21"));
    }
}
