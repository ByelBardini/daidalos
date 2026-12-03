//! Menu de ações de um item (o "…", o botão direito, Shift+F10). Teclado:
//! ↑/↓ andam com volta, Enter escolhe, Esc fecha.

use dioxus::prelude::*;

/// Uma linha do menu: o texto, o atalho que ela lembra (`kbd`) e se a ação
/// destrói algo (vai para baixo do separador, em `destructive-text`).
///
/// # Examples
///
/// ```
/// use daidalos_app::components::ActionMenuItem;
/// use dioxus::prelude::*;
///
/// fn rename_item() -> ActionMenuItem {
///     ActionMenuItem {
///         label: "Renomear".to_owned(),
///         shortcut: Some("F2".to_owned()),
///         destructive: false,
///         on_select: EventHandler::new(|()| {}),
///     }
/// }
/// # fn menu() -> Element {
/// #     assert!(!rename_item().destructive);
/// #     rsx! {}
/// # }
/// # VirtualDom::new(menu).rebuild_in_place();
/// ```
#[derive(Clone, PartialEq)]
pub struct ActionMenuItem {
    /// O texto da ação, já traduzido.
    pub label: String,
    /// O atalho mostrado à direita ("F2", "Del").
    pub shortcut: Option<String>,
    /// Ação que destrói algo: separada das outras e em vermelho.
    pub destructive: bool,
    /// Chamado ao escolher a linha (clique ou Enter).
    pub on_select: EventHandler<()>,
}

/// O que uma tecla faz no menu, dado o item focado e quantos há.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuKeyStep {
    Focus(usize),
    Choose(usize),
    Close,
    Ignore,
}

fn menu_key_step(key: &Key, focused: usize, len: usize) -> MenuKeyStep {
    if len == 0 {
        return if *key == Key::Escape {
            MenuKeyStep::Close
        } else {
            MenuKeyStep::Ignore
        };
    }
    match key {
        Key::ArrowDown => MenuKeyStep::Focus((focused + 1) % len),
        Key::ArrowUp => MenuKeyStep::Focus(focused.checked_sub(1).unwrap_or(len - 1)),
        Key::Enter => MenuKeyStep::Choose(focused),
        Key::Escape => MenuKeyStep::Close,
        _ => MenuKeyStep::Ignore,
    }
}

/// O índice antes do qual entra o separador: o primeiro destrutivo que não
/// abre o menu (separador no topo não separa nada).
fn separator_before(destructive_flags: impl IntoIterator<Item = bool>) -> Option<usize> {
    destructive_flags
        .into_iter()
        .position(|destructive| destructive)
        .filter(|&index| index > 0)
}

const fn menu_item_class(destructive: bool, focused: bool) -> &'static str {
    match (destructive, focused) {
        (false, false) => "menu__item",
        (false, true) => "menu__item menu__item--focused",
        (true, false) => "menu__item menu__item--destructive",
        (true, true) => "menu__item menu__item--destructive menu__item--focused",
    }
}

/// Menu de ações (`ul.menu role="menu"`). Abre com o foco na primeira linha e
/// o recebe ao montar, para que as setas funcionem sem clicar.
///
/// # Examples
///
/// ```
/// use daidalos_app::components::{ActionMenu, ActionMenuItem};
/// use dioxus::prelude::*;
///
/// fn map_actions() -> Element {
///     let open = ActionMenuItem {
///         label: "Abrir".to_owned(),
///         shortcut: Some("Enter".to_owned()),
///         destructive: false,
///         on_select: EventHandler::new(|()| {}),
///     };
///     rsx! { ActionMenu { label: "Ações de Cripta", items: vec![open], on_close: |()| {} } }
/// }
/// # let mut dom = VirtualDom::new(map_actions);
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("role=\"menuitem\""));
/// ```
#[component]
pub fn ActionMenu(
    #[props(into)] label: String,
    items: Vec<ActionMenuItem>,
    on_close: EventHandler<()>,
) -> Element {
    let mut focused = use_signal(|| 0_usize);
    let separator = separator_before(items.iter().map(|item| item.destructive));
    let keyed_items = items.clone();
    rsx! {
        ul {
            class: "menu",
            role: "menu",
            tabindex: "-1",
            "aria-label": "{label}",
            onmounted: move |event| async move {
                // Sem janela (SSR, testes) o foco não existe: nada a fazer.
                let _ = event.data().set_focus(true).await;
            },
            onkeydown: move |event| {
                match menu_key_step(&event.key(), focused(), keyed_items.len()) {
                    MenuKeyStep::Focus(index) => focused.set(index),
                    MenuKeyStep::Choose(index) => keyed_items[index].on_select.call(()),
                    MenuKeyStep::Close => on_close.call(()),
                    MenuKeyStep::Ignore => return,
                }
                event.prevent_default();
                event.stop_propagation();
            },
            for (index, item) in items.into_iter().enumerate() {
                if separator == Some(index) {
                    li { class: "menu__separator", role: "separator" }
                }
                li {
                    class: menu_item_class(item.destructive, focused() == index),
                    role: "menuitem",
                    tabindex: "-1",
                    onclick: move |_| item.on_select.call(()),
                    "{item.label}"
                    if let Some(shortcut) = item.shortcut {
                        kbd { "{shortcut}" }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;
    use crate::components::key_events::{listeners_of, press_key};

    /// Os rótulos escolhidos, na ordem; e quantas vezes o menu pediu para fechar.
    #[derive(Clone, Default)]
    struct MenuRecorder {
        chosen: Rc<RefCell<Vec<&'static str>>>,
        closed: Rc<RefCell<u32>>,
    }

    impl PartialEq for MenuRecorder {
        fn eq(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.chosen, &other.chosen)
        }
    }

    fn recorded_item(
        recorder: &MenuRecorder,
        label: &'static str,
        destructive: bool,
    ) -> ActionMenuItem {
        let chosen = recorder.chosen.clone();
        ActionMenuItem {
            label: label.to_owned(),
            shortcut: None,
            destructive,
            on_select: EventHandler::new(move |()| chosen.borrow_mut().push(label)),
        }
    }

    #[component]
    fn MapMenu(recorder: MenuRecorder) -> Element {
        let closed = recorder.closed.clone();
        let mut open = recorded_item(&recorder, "Abrir", false);
        open.shortcut = Some("Enter".to_owned());
        let items = vec![
            open,
            recorded_item(&recorder, "Renomear", false),
            recorded_item(&recorder, "Mover para a lixeira", true),
        ];
        rsx! {
            ActionMenu {
                label: "Ações de Cripta",
                items,
                on_close: move |()| *closed.borrow_mut() += 1,
            }
        }
    }

    fn menu_dom(recorder: &MenuRecorder) -> VirtualDom {
        let props = MapMenuProps {
            recorder: recorder.clone(),
        };
        VirtualDom::new_with_props(MapMenu, props)
    }

    #[test]
    fn separator_sits_right_before_the_destructive_item() {
        let mut dom = menu_dom(&MenuRecorder::default());
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let rename = html.find("Renomear").expect("rename");
        let separator = html.find("role=\"separator\"").expect("separator");
        let trash = html
            .find("class=\"menu__item menu__item--destructive\"")
            .expect("the destructive item");
        assert!(rename < separator && separator < trash, "{html}");
        assert_eq!(html.matches("role=\"separator\"").count(), 1, "{html}");
        assert!(html.contains("aria-label=\"Ações de Cripta\""), "{html}");
        assert!(html.contains("<kbd>Enter</kbd>"), "{html}");
    }

    #[test]
    fn first_item_starts_focused() {
        let mut dom = menu_dom(&MenuRecorder::default());
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let focused = html.find("menu__item--focused").expect("one focused item");
        let open = html.find("Abrir").expect("open");
        let rename = html.find("Renomear").expect("rename");
        assert!(focused < open && open < rename, "{html}");
    }

    #[test]
    fn arrow_down_wraps_back_to_the_first_and_enter_chooses_it() {
        let recorder = MenuRecorder::default();
        let mut dom = menu_dom(&recorder);
        let keydown = listeners_of(&mut dom, "keydown")[0];
        for _ in 0..3 {
            press_key(&dom, keydown, Key::ArrowDown);
        }
        press_key(&dom, keydown, Key::Enter);
        assert_eq!(*recorder.chosen.borrow(), vec!["Abrir"]);
        press_key(&dom, keydown, Key::ArrowUp);
        press_key(&dom, keydown, Key::Enter);
        assert_eq!(
            *recorder.chosen.borrow(),
            vec!["Abrir", "Mover para a lixeira"]
        );
    }

    #[test]
    fn escape_asks_to_close() {
        let recorder = MenuRecorder::default();
        let mut dom = menu_dom(&recorder);
        let keydown = listeners_of(&mut dom, "keydown")[0];
        press_key(&dom, keydown, Key::Escape);
        assert_eq!(*recorder.closed.borrow(), 1);
        assert!(recorder.chosen.borrow().is_empty());
    }

    #[test]
    fn key_steps_wrap_both_ways_and_survive_an_empty_menu() {
        assert_eq!(menu_key_step(&Key::ArrowDown, 2, 3), MenuKeyStep::Focus(0));
        assert_eq!(menu_key_step(&Key::ArrowUp, 0, 3), MenuKeyStep::Focus(2));
        assert_eq!(menu_key_step(&Key::Enter, 1, 3), MenuKeyStep::Choose(1));
        assert_eq!(menu_key_step(&Key::Enter, 0, 0), MenuKeyStep::Ignore);
        assert_eq!(menu_key_step(&Key::Escape, 0, 0), MenuKeyStep::Close);
    }

    #[test]
    fn no_separator_when_the_destructive_item_opens_the_menu() {
        assert_eq!(separator_before([true, false]), None);
        assert_eq!(separator_before([false, false]), None);
        assert_eq!(separator_before([false, true, true]), Some(1));
    }
}
