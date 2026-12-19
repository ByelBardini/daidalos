//! O botão "grid" do rodapé (tela `#grid-oculto`), que abre o
//! [`GridPopover`] e guarda se ele está aberto.

use daidalos_core::document::GridSettings;
use dioxus::prelude::*;

use super::grid_popover::GridPopover;
use crate::components::{Icon, IconName};
use crate::i18n::use_translator;

/// O foco volta à moldura, senão os atalhos morrem com o popover.
const FOCUS_FRAME: &str = "document.querySelector('.editor-frame')?.focus();";

/// O botão "grid" ("grid oculto" com o grid escondido) e, aberto, o
/// [`GridPopover`] sobre ele. Sem `settings` (mapa abrindo) o botão fica
/// desabilitado; `disabled` (salvamento parado) trava o conteúdo do popover,
/// não o botão. `on_preview` e `on_change` são os do popover; ao fechar,
/// `on_preview` recebe `None`.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::GridControl;
/// use daidalos_app::i18n::Translator;
/// use daidalos_core::document::GridSettings;
/// use dioxus::prelude::*;
///
/// fn control() -> Element {
///     rsx! {
///         GridControl {
///             settings: Some(GridSettings::default()),
///             on_preview: |_| {},
///             on_change: |_| {},
///         }
///     }
/// }
/// # let mut dom = VirtualDom::new(control);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains(">grid</span>"));
/// ```
#[component]
pub fn GridControl(
    settings: Option<GridSettings>,
    #[props(default)] disabled: bool,
    on_preview: EventHandler<Option<GridSettings>>,
    on_change: EventHandler<GridSettings>,
) -> Element {
    let translator = use_translator();
    let mut open = use_signal(|| false);
    let close = use_callback(move |()| {
        open.set(false);
        document::eval(FOCUS_FRAME);
    });
    let shown = settings.filter(|_| open());
    let label_key = match settings {
        Some(grid) if !grid.visible => "editor-grid-hidden",
        _ => "editor-grid",
    };
    rsx! {
        div { class: "grid-control",
            button {
                class: "grid-control__button",
                r#type: "button",
                disabled: settings.is_none(),
                aria_haspopup: "dialog",
                aria_expanded: shown.is_some().to_string(),
                onclick: move |_| {
                    if open() {
                        on_preview.call(None);
                        close.call(());
                    } else {
                        open.set(true);
                    }
                },
                Icon { name: IconName::GridLines }
                span { {translator.tr(label_key)} }
                span { class: "grid-control__chevron", Icon { name: IconName::ChevronDown } }
            }
            if let Some(settings) = shown {
                GridPopover { settings, disabled, on_preview, on_change, on_close: close }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;
    use crate::i18n::Translator;
    use crate::routes::library::fixtures::dom_events::{mount, mouse, rerender};

    #[derive(Clone, Default)]
    struct PreviewLog(Rc<RefCell<Vec<Option<GridSettings>>>>);

    impl PartialEq for PreviewLog {
        fn eq(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.0, &other.0)
        }
    }

    #[component]
    fn Logged(log: PreviewLog, settings: Option<GridSettings>) -> Element {
        rsx! {
            GridControl {
                settings,
                on_preview: move |next| log.0.borrow_mut().push(next),
                on_change: |_| {},
            }
        }
    }

    fn control(settings: Option<GridSettings>) -> (VirtualDom, PreviewLog) {
        let log = PreviewLog::default();
        let props = LoggedProps {
            log: log.clone(),
            settings,
        };
        let dom = VirtualDom::new_with_props(Logged, props);
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        (dom, log)
    }

    fn render(settings: Option<GridSettings>) -> String {
        let (mut dom, _) = control(settings);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn hidden() -> GridSettings {
        GridSettings {
            visible: false,
            ..GridSettings::default()
        }
    }

    #[test]
    fn the_button_tells_whether_the_grid_is_hidden() {
        let shown = render(Some(GridSettings::default()));
        assert!(shown.contains(">grid</span>"), "{shown}");
        assert!(shown.contains("aria-haspopup=\"dialog\""), "{shown}");
        assert!(shown.contains("aria-expanded=\"false\""), "{shown}");
        assert!(!shown.contains(" disabled"), "{shown}");
        let off = render(Some(hidden()));
        assert!(off.contains(">grid oculto</span>"), "{off}");
    }

    #[test]
    fn the_button_draws_the_grid_icon_and_the_opening_arrow() {
        let html = render(Some(GridSettings::default()));
        assert_eq!(html.matches("<svg").count(), 2, "{html}");
        assert!(html.contains("grid-control__chevron"), "{html}");
    }

    #[test]
    fn without_a_map_the_button_is_disabled() {
        let html = render(None);
        assert!(html.contains(">grid</span>"), "{html}");
        assert!(html.contains(" disabled"), "{html}");
    }

    #[test]
    fn a_click_opens_and_closes_the_popover() {
        let (mut dom, log) = control(Some(GridSettings::default()));
        let button = mount(&mut dom).with_attr("aria-expanded", "false");
        mouse(&dom, "click", button);
        rerender(&mut dom);
        let open = dioxus_ssr::render(&dom);
        assert!(open.contains("Grid do mapa"), "{open}");
        assert!(log.0.borrow().is_empty());
        mouse(&dom, "click", button);
        rerender(&mut dom);
        let closed = dioxus_ssr::render(&dom);
        assert!(!closed.contains("Grid do mapa"), "{closed}");
        assert_eq!(*log.0.borrow(), [None]);
    }
}
