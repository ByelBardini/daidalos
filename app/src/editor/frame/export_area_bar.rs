//! A barra do modo de marcar a área (tela `#area-marcando`): o tamanho,
//! "Cancelar" e "Usar esta área".

use daidalos_core::document::ExportArea;
use dioxus::prelude::*;

use crate::components::{PrimaryButton, PrimaryButtonKind, SecondaryButton, SecondaryButtonSize};
use crate::i18n::{MessageArg, use_translator};

/// O que a barra pede.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::ExportAreaBarAction;
///
/// assert_ne!(ExportAreaBarAction::Confirm, ExportAreaBarAction::Cancel);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportAreaBarAction {
    /// Gravar o retângulo no mapa.
    Confirm,
    /// Sair sem mudar o mapa.
    Cancel,
}

/// A barra com o tamanho de `area`; sem retângulo, "Usar esta área" fica
/// desligado.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::ExportAreaBar;
/// use daidalos_app::i18n::Translator;
/// use dioxus::prelude::*;
///
/// fn bar() -> Element {
///     rsx! { ExportAreaBar { area: None, on_action: |_| {} } }
/// }
/// # let mut dom = VirtualDom::new(bar);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// ```
#[component]
pub fn ExportAreaBar(
    area: Option<ExportArea>,
    on_action: EventHandler<ExportAreaBarAction>,
) -> Element {
    let translator = use_translator();
    let size = match area {
        Some(area) => translator.tr_with(
            "export-bar-size",
            &[
                ("columns", MessageArg::from(area.columns())),
                ("rows", MessageArg::from(area.rows())),
            ],
        ),
        None => translator.tr("export-bar-empty"),
    };
    rsx! {
        div {
            class: "style-bar export-area-bar",
            role: "toolbar",
            aria_label: translator.tr("export-bar-title"),
            // O clique na barra não desenha retângulo no mapa embaixo dela.
            onmousedown: move |event| event.stop_propagation(),
            onmousemove: move |event| event.stop_propagation(),
            ondoubleclick: move |event| event.stop_propagation(),
            span { class: "style-bar__title", {translator.tr("export-bar-title")} }
            span { class: "export-area-bar__size", "{size}" }
            span { class: "style-bar__divider" }
            SecondaryButton {
                label: translator.tr("export-bar-cancel"),
                size: SecondaryButtonSize::Small,
                onclick: move |_| on_action.call(ExportAreaBarAction::Cancel),
            }
            PrimaryButton {
                label: translator.tr("export-bar-confirm"),
                kind: PrimaryButtonKind::Button,
                inline: true,
                busy: area.is_none(),
                onclick: move |_| on_action.call(ExportAreaBarAction::Confirm),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use daidalos_core::geometry::CellCoord;

    use super::*;
    use crate::i18n::Translator;
    use crate::routes::library::fixtures::dom_events::{mount, mouse};

    #[derive(Clone, Default)]
    struct Actions(Rc<RefCell<Vec<ExportAreaBarAction>>>);

    impl PartialEq for Actions {
        fn eq(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.0, &other.0)
        }
    }

    #[component]
    fn Logged(actions: Actions, marked: bool) -> Element {
        let area =
            marked.then(|| ExportArea::new(CellCoord::new(0, 0), 11, 8).expect("valid area"));
        let sink = actions.0.clone();
        rsx! { ExportAreaBar { area, on_action: move |action| sink.borrow_mut().push(action) } }
    }

    fn bar(marked: bool) -> (VirtualDom, Actions) {
        let actions = Actions::default();
        let props = LoggedProps {
            actions: actions.clone(),
            marked,
        };
        let dom = VirtualDom::new_with_props(Logged, props);
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        (dom, actions)
    }

    fn render(marked: bool) -> String {
        let (mut dom, _) = bar(marked);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn shows_the_size_and_both_buttons() {
        let html = render(true);
        for text in [
            "Área de exportação",
            "11 × 8 células",
            "Cancelar",
            "Usar esta área",
        ] {
            assert!(html.contains(text), "{text}: {html}");
        }
        assert!(!html.contains("disabled"), "{html}");
    }

    #[test]
    fn without_a_rectangle_it_cannot_be_used() {
        let html = render(false);
        assert!(html.contains("arraste no mapa"), "{html}");
        assert!(html.contains("disabled"), "{html}");
    }

    #[test]
    fn each_button_asks_for_its_action() {
        let mut asked = Vec::new();
        for index in 0..2 {
            let (mut dom, actions) = bar(true);
            let button = mount(&mut dom).of("click")[index];
            mouse(&dom, "click", button);
            asked.extend(actions.0.take());
        }
        asked.sort_by_key(|action| *action == ExportAreaBarAction::Cancel);
        assert_eq!(
            asked,
            [ExportAreaBarAction::Confirm, ExportAreaBarAction::Cancel]
        );
    }
}
