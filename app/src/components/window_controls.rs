//! Os controles da janela sem moldura: minimizar, maximizar/restaurar, fechar e
//! a área vazia que arrasta. Só aparecem com a janela no contexto
//! ([`WindowChromeHandle`]); sem ela (testes, mockup) não desenham nada.

use dioxus::prelude::*;

use crate::i18n::use_translator;
use crate::services::WindowChromeHandle;

/// Os rótulos dos três botões, já traduzidos por quem desenha a barra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowControlLabels {
    /// "Minimizar".
    pub minimize: String,
    /// "Maximizar".
    pub maximize: String,
    /// "Restaurar" (com a janela maximizada).
    pub restore: String,
    /// "Fechar".
    pub close: String,
}

/// Os quatro rótulos traduzidos (`window-*` do `window.ftl`), para quem
/// desenha uma barra com [`WindowControls`].
#[must_use]
pub fn use_window_control_labels() -> WindowControlLabels {
    let translator = use_translator();
    WindowControlLabels {
        minimize: translator.tr("window-minimize"),
        maximize: translator.tr("window-maximize"),
        restore: translator.tr("window-restore"),
        close: translator.tr("window-close"),
    }
}

/// Minimizar, maximizar ↔ restaurar e fechar, colados à direita da barra.
/// Fora do Tab, como os nativos (o teclado tem Alt+Espaço, Alt+F4, Win+setas).
///
/// # Examples
///
/// ```
/// use daidalos_app::components::{WindowControlLabels, WindowControls};
/// use dioxus::prelude::*;
///
/// fn bar() -> Element {
///     let labels = WindowControlLabels {
///         minimize: "Minimizar".into(),
///         maximize: "Maximizar".into(),
///         restore: "Restaurar".into(),
///         close: "Fechar".into(),
///     };
///     rsx! { WindowControls { labels } }
/// }
/// # let mut dom = VirtualDom::new(bar);
/// # dom.rebuild_in_place();
/// // Sem a janela no contexto, nada aparece.
/// # assert_eq!(dioxus_ssr::render(&dom), "");
/// ```
#[component]
pub fn WindowControls(labels: WindowControlLabels) -> Element {
    let Some(window) = try_use_context::<WindowChromeHandle>() else {
        return rsx! {};
    };
    let (maximize_label, maximize_glyph) = if window.is_maximized() {
        (labels.restore, RESTORE_GLYPH)
    } else {
        (labels.maximize, MAXIMIZE_GLYPH)
    };
    let (minimize, toggle, close) = (window.clone(), window.clone(), window);
    rsx! {
        div { class: "window-controls",
            WindowControlButton { label: labels.minimize, glyph: MINIMIZE_GLYPH, onclick: move |()| minimize.minimize() }
            WindowControlButton { label: maximize_label, glyph: maximize_glyph, onclick: move |()| toggle.toggle_maximize() }
            WindowControlButton { label: labels.close, glyph: CLOSE_GLYPH, close: true, onclick: move |()| close.close() }
        }
    }
}

#[component]
fn WindowControlButton(
    label: String,
    glyph: &'static str,
    #[props(default)] close: bool,
    onclick: EventHandler<()>,
) -> Element {
    let class = if close {
        "window-control window-control--close"
    } else {
        "window-control"
    };
    rsx! {
        button {
            class,
            r#type: "button",
            tabindex: "-1",
            title: "{label}",
            aria_label: "{label}",
            onclick: move |_| onclick.call(()),
            svg {
                class: "window-control__glyph",
                view_box: "0 0 10 10",
                "aria-hidden": "true",
                path { d: glyph }
            }
        }
    }
}

/// A área vazia da barra: segurar o botão esquerdo arrasta a janela e o
/// duplo clique maximiza ou restaura.
///
/// # Examples
///
/// ```
/// use daidalos_app::components::WindowDragRegion;
/// use dioxus::prelude::*;
///
/// fn bar() -> Element {
///     rsx! { WindowDragRegion {} }
/// }
/// # let mut dom = VirtualDom::new(bar);
/// # dom.rebuild_in_place();
/// # assert_eq!(dioxus_ssr::render(&dom), "");
/// ```
#[component]
pub fn WindowDragRegion() -> Element {
    let Some(window) = try_use_context::<WindowChromeHandle>() else {
        return rsx! {};
    };
    let toggle = window.clone();
    rsx! {
        div {
            class: "window-drag",
            onmousedown: move |event: MouseEvent| {
                if event.trigger_button() == Some(dioxus::html::input_data::MouseButton::Primary) {
                    window.start_drag();
                }
            },
            ondoubleclick: move |_| toggle.toggle_maximize(),
        }
    }
}

// Glifos de 10 px com traço de 1 px, no desenho dos botões do próprio Windows.
const MINIMIZE_GLYPH: &str = "M0 5.5h10";
const MAXIMIZE_GLYPH: &str = "M0.5 0.5h9v9h-9z";
const RESTORE_GLYPH: &str = "M2.5 2.5h7v7h-7z M2.5 0.5h7v7";
const CLOSE_GLYPH: &str = "M0.5 0.5l9 9 M9.5 0.5l-9 9";

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use super::*;
    use crate::services::WindowChrome;

    #[derive(Default)]
    struct RecordingChrome {
        calls: RefCell<Vec<&'static str>>,
        maximized: Cell<bool>,
    }

    impl WindowChrome for RecordingChrome {
        fn minimize(&self) {
            self.calls.borrow_mut().push("minimize");
        }
        fn toggle_maximize(&self) {
            self.calls.borrow_mut().push("toggle_maximize");
            self.maximized.set(!self.maximized.get());
        }
        fn is_maximized(&self) -> bool {
            self.maximized.get()
        }
        fn close(&self) {
            self.calls.borrow_mut().push("close");
        }
        fn start_drag(&self) {
            self.calls.borrow_mut().push("start_drag");
        }
    }

    fn labels() -> WindowControlLabels {
        WindowControlLabels {
            minimize: "Minimizar".into(),
            maximize: "Maximizar".into(),
            restore: "Restaurar".into(),
            close: "Fechar".into(),
        }
    }

    #[component]
    fn WithWindow(maximized: bool) -> Element {
        let chrome: Rc<dyn WindowChrome> = Rc::new(RecordingChrome {
            maximized: Cell::new(maximized),
            ..RecordingChrome::default()
        });
        use_context_provider(|| WindowChromeHandle::new(chrome, Signal::new(maximized)));
        rsx! {
            WindowDragRegion {}
            WindowControls { labels: labels() }
        }
    }

    fn render(maximized: bool) -> String {
        let mut dom = VirtualDom::new_with_props(WithWindow, WithWindowProps { maximized });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn with_the_window_shows_the_three_named_buttons_out_of_tab() {
        let html = render(false);
        for label in ["Minimizar", "Maximizar", "Fechar"] {
            assert!(
                html.contains(&format!("aria-label=\"{label}\"")),
                "{label}: {html}"
            );
        }
        assert_eq!(html.matches("tabindex=\"-1\"").count(), 3, "{html}");
        assert!(html.contains("window-control--close"), "{html}");
        assert!(html.contains("class=\"window-drag\""), "{html}");
    }

    #[test]
    fn maximized_window_offers_restore_instead_of_maximize() {
        let html = render(true);
        assert!(html.contains("aria-label=\"Restaurar\""), "{html}");
        assert!(!html.contains("aria-label=\"Maximizar\""), "{html}");
    }

    #[test]
    fn without_the_window_nothing_is_drawn() {
        let mut dom = VirtualDom::new(|| {
            rsx! {
                WindowDragRegion {}
                WindowControls { labels: labels() }
            }
        });
        dom.rebuild_in_place();
        assert_eq!(dioxus_ssr::render(&dom), "");
    }
}
