//! Combobox do tema no painel Objetos: temas do set, kits e "Seus objetos",
//! filtrados pelo nome enquanto se digita.

use dioxus::prelude::*;

use super::catalog::{Shelf, matches_search};
use crate::components::{Icon, IconName};
use crate::i18n::{Translator, use_translator};
use crate::services::ObjectTheme;

const LIST_ID: &str = "objects-shelf-list";

/// As prateleiras cujo nome casa com a busca, na ordem da lista.
fn matching(kits: &[String], query: &str, translator: &Translator) -> Vec<Shelf> {
    let themes = ObjectTheme::ALL.map(Shelf::Theme).into_iter();
    let kits = kits.iter().cloned().map(Shelf::Kit);
    let all = themes.chain(kits).chain([Shelf::Uploads]);
    all.filter(|shelf| matches_search(&shelf.label(translator), query))
        .collect()
}

#[derive(Clone, Copy, PartialEq)]
struct ComboState {
    expanded: Signal<bool>,
    query: Signal<String>,
    active: Signal<usize>,
}

impl ComboState {
    fn open_on(mut self, index: usize) {
        self.query.set(String::new());
        self.active.set(index);
        self.expanded.set(true);
    }

    fn close(mut self) {
        self.expanded.set(false);
        self.query.set(String::new());
    }

    fn search(mut self, text: String) {
        self.query.set(text);
        self.active.set(0);
        self.expanded.set(true);
    }

    fn step(mut self, by: isize, count: usize) {
        if count == 0 {
            return;
        }
        let back = if by < 0 { count - 1 } else { 1 };
        let next = (*self.active.peek() + back) % count;
        self.active.set(next);
    }
}

#[component]
pub(super) fn ShelfCombobox(
    open: Shelf,
    kits: Vec<String>,
    on_pick: EventHandler<Shelf>,
) -> Element {
    let translator = use_translator();
    let state = ComboState {
        expanded: use_signal(|| false),
        query: use_signal(String::new),
        active: use_signal(|| 0),
    };
    let options = matching(&kits, &(state.query)(), &translator);
    let all = matching(&kits, "", &translator);
    let current = all.iter().position(|shelf| *shelf == open).unwrap_or(0);
    let pick = use_callback(move |shelf: Shelf| {
        state.close();
        on_pick.call(shelf);
    });
    rsx! {
        // As teclas digitadas aqui não são atalhos do editor.
        div { class: "shelf-combo", onkeydown: |event| event.stop_propagation(),
            ComboField { state, label: open.label(&translator), current, options: options.clone(), pick }
            if (state.expanded)() {
                ComboList { state, open, options, pick }
            }
        }
    }
}

#[component]
fn ComboField(
    state: ComboState,
    label: String,
    current: usize,
    options: Vec<Shelf>,
    pick: Callback<Shelf>,
) -> Element {
    let translator = use_translator();
    let expanded = (state.expanded)();
    let shown = if expanded {
        (state.query)()
    } else {
        label.clone()
    };
    let closed_label = label.clone();
    let typed = move |event: FormEvent| {
        let text = event.value();
        // Fechado, o campo mostra o nome atual: o que se digita chega depois dele.
        let fresh = text.strip_prefix(closed_label.as_str());
        match fresh.filter(|_| !*state.expanded.peek()) {
            Some(rest) => state.search(rest.to_owned()),
            None => state.search(text),
        }
    };
    let keyed = move |event: KeyboardEvent| {
        let key = event.key();
        if !*state.expanded.peek() {
            if matches!(key, Key::ArrowDown | Key::ArrowUp | Key::Enter) {
                event.prevent_default();
                state.open_on(current);
            }
            return;
        }
        match key {
            Key::ArrowDown => state.step(1, options.len()),
            Key::ArrowUp => state.step(-1, options.len()),
            Key::Escape => state.close(),
            Key::Enter => {
                if let Some(shelf) = options.get(*state.active.peek()) {
                    pick.call(shelf.clone());
                }
            }
            _ => return,
        }
        event.prevent_default();
    };
    rsx! {
        input {
            class: "shelf-combo__field",
            r#type: "text",
            role: "combobox",
            autocomplete: "off",
            spellcheck: "false",
            aria_label: translator.tr("object-theme"),
            aria_expanded: expanded.to_string(),
            aria_controls: LIST_ID,
            aria_autocomplete: "list",
            aria_activedescendant: expanded.then(|| option_id((state.active)())),
            placeholder: "{label}",
            value: "{shown}",
            oninput: typed,
            onkeydown: keyed,
            onclick: move |_| {
                if *state.expanded.peek() {
                    state.close();
                } else {
                    state.open_on(current);
                }
            },
            onblur: move |_| state.close(),
        }
        span { class: "shelf-combo__chevron", aria_hidden: "true",
            Icon { name: IconName::ChevronDown }
        }
    }
}

fn option_id(index: usize) -> String {
    format!("{LIST_ID}-{index}")
}

/// Traz a opção para dentro da lista mexendo só no `scrollTop` dela. O
/// `scrollIntoView` rolaria o painel inteiro, e o `scroll_to` do Dioxus 0.7 é ele com
/// `block: start` (manda `vertical`, que o navegador ignora).
fn reveal_script(index: usize) -> String {
    let option = option_id(index);
    format!(
        "const list = document.getElementById('{LIST_ID}');
         const option = document.getElementById('{option}');
         if (list && option) {{
             const bottom = option.offsetTop + option.offsetHeight;
             if (option.offsetTop < list.scrollTop) list.scrollTop = option.offsetTop;
             else if (bottom > list.scrollTop + list.clientHeight) list.scrollTop = bottom - list.clientHeight;
         }}"
    )
}

#[component]
fn ComboList(
    state: ComboState,
    open: Shelf,
    options: Vec<Shelf>,
    pick: Callback<Shelf>,
) -> Element {
    let translator = use_translator();
    let first_kit = options
        .iter()
        .position(|shelf| matches!(shelf, Shelf::Kit(_)));
    rsx! {
        div {
            class: "shelf-combo__list",
            id: LIST_ID,
            role: "listbox",
            // Sem isto o clique numa opção tiraria o foco do campo, e o `blur` fecharia antes.
            onmousedown: |event| event.prevent_default(),
            if options.is_empty() {
                p { class: "shelf-combo__empty", role: "status", {translator.tr("object-theme-empty")} }
            }
            for (index, shelf) in options.into_iter().enumerate() {
                div { key: "{shelf.value()}", role: "presentation",
                    if first_kit == Some(index) {
                        p { class: "shelf-combo__group", {translator.tr("kits-theme-group")} }
                    }
                    ComboOption {
                        index,
                        active: (state.active)() == index,
                        selected: shelf == open,
                        shelf,
                        pick,
                    }
                }
            }
        }
    }
}

#[component]
fn ComboOption(
    index: usize,
    active: bool,
    selected: bool,
    shelf: Shelf,
    pick: Callback<Shelf>,
) -> Element {
    let translator = use_translator();
    use_effect(use_reactive!(|(active, index)| {
        if active {
            document::eval(&reveal_script(index));
        }
    }));
    let label = shelf.label(&translator);
    let value = shelf.value();
    rsx! {
        div {
            class: if active { "shelf-combo__option shelf-combo__option--active" } else { "shelf-combo__option" },
            id: option_id(index),
            role: "option",
            aria_selected: selected.to_string(),
            "data-value": "{value}",
            title: "{label}",
            onclick: move |_| pick.call(shelf.clone()),
            "{label}"
        }
    }
}

#[cfg(test)]
mod tests;
