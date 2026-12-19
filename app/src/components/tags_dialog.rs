//! "Tags…" de um item (mapa ou objeto): o campo que filtra ou cria, as tags com
//! a contagem e a trava na 20ª ([`MAX_TAGS_PER_MAP`]). Quem abre monta o título
//! e grava o que o diálogo devolve.

use daidalos_core::library::{MAX_TAGS_PER_MAP, TagName};
use dioxus::prelude::*;

use super::{CheckboxField, Dialog, PrimaryButton, PrimaryButtonKind, SecondaryButton};
use crate::i18n::{MessageArg, use_translator};

/// Uma tag que o diálogo oferece e quantos itens a usam.
///
/// # Examples
///
/// ```
/// use daidalos_app::components::TagChoice;
/// use daidalos_core::library::TagName;
///
/// let choice = TagChoice { name: TagName::new("floresta")?, count: 14 };
/// assert_eq!(choice.count, 14);
/// # Ok::<(), daidalos_core::library::TagNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagChoice {
    /// O nome, único sem diferenciar caixa.
    pub name: TagName,
    /// Quantos itens a usam.
    pub count: u32,
}

/// Uma linha da lista: a tag e se está marcada.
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
    /// Marcada que não está na lista entra no fim, com o uso do próprio item.
    fn new(all: &[TagChoice], marked: &[TagName]) -> Self {
        let marked_keys: Vec<String> = marked.iter().map(TagName::folded).collect();
        let mut options: Vec<TagOption> = all
            .iter()
            .map(|tag| TagOption {
                name: tag.name.clone(),
                count: tag.count,
                checked: marked_keys.contains(&tag.name.folded()),
            })
            .collect();
        let listed: Vec<String> = all.iter().map(|tag| tag.name.folded()).collect();
        let missing = marked
            .iter()
            .filter(|mark| !listed.contains(&mark.folded()));
        options.extend(missing.map(|mark| TagOption {
            name: mark.clone(),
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

/// O diálogo das tags marcadas em `marked`, entre as de `tags`. `on_save` recebe
/// os nomes marcados, na ordem da lista. `count_key` é a mensagem do contador
/// ("2 de 20 tags neste mapa."), com `$count` e `$max`; o padrão fala do mapa.
///
/// # Examples
///
/// ```
/// use daidalos_app::components::TagsDialog;
/// use daidalos_app::i18n::Translator;
/// use dioxus::prelude::*;
///
/// fn stump_tags() -> Element {
///     rsx! {
///         TagsDialog {
///             title: "Tags de “Toco”",
///             tags: Vec::new(),
///             marked: Vec::new(),
///             on_save: |_| {},
///             on_close: |()| {},
///         }
///     }
/// }
/// # let mut dom = VirtualDom::new(stump_tags);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Tags de “Toco”"));
/// ```
#[component]
pub fn TagsDialog(
    #[props(into)] title: String,
    tags: Vec<TagChoice>,
    marked: Vec<TagName>,
    #[props(default = "library-tags-count")] count_key: &'static str,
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
            p { class: "dialog__text", {translator.tr_with(count_key, &counter)} }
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
mod tests;
