//! Os botões de espelho e de ordem das barras da seleção (objetos, formas e
//! paredes), só com ícone.

use dioxus::prelude::*;

use crate::components::{Icon, IconName};
use crate::editor::object_placing::Mirror;
use crate::editor::shape_actions::ArrangeAction;
use crate::i18n::use_translator;

/// Os 4 botões das barras de formas e paredes, depois de um divisor.
#[component]
pub(super) fn ArrangeButtons(on_arrange: EventHandler<ArrangeAction>) -> Element {
    rsx! {
        span { class: "style-bar__divider" }
        MirrorButtons { on_mirror: move |axis| on_arrange.call(ArrangeAction::Mirror(axis)) }
        span { class: "style-bar__divider" }
        OrderButtons {
            on_arrange: move |front| {
                let action = if front {
                    ArrangeAction::BringToFront
                } else {
                    ArrangeAction::SendToBack
                };
                on_arrange.call(action);
            },
        }
    }
}

/// Os dois espelhos; com `flipped` (horizontal, vertical), cada um mostra se
/// está ligado.
#[component]
pub(super) fn MirrorButtons(
    flipped: Option<(bool, bool)>,
    on_mirror: EventHandler<Mirror>,
) -> Element {
    rsx! {
        ActionButton {
            action: "mirror-horizontal",
            icon: IconName::FlipHorizontal,
            pressed: flipped.map(|on| on.0),
            on_press: move |()| on_mirror.call(Mirror::Horizontal),
        }
        ActionButton {
            action: "mirror-vertical",
            icon: IconName::FlipVertical,
            pressed: flipped.map(|on| on.1),
            on_press: move |()| on_mirror.call(Mirror::Vertical),
        }
    }
}

/// Para a frente (`true`) e para trás.
#[component]
pub(super) fn OrderButtons(on_arrange: EventHandler<bool>) -> Element {
    rsx! {
        ActionButton {
            action: "to-front",
            icon: IconName::ToFront,
            on_press: move |()| on_arrange.call(true),
        }
        ActionButton {
            action: "to-back",
            icon: IconName::ToBack,
            on_press: move |()| on_arrange.call(false),
        }
    }
}

/// Botão só com ícone; o nome e o atalho ficam na dica e no leitor de tela.
#[component]
pub(super) fn ActionButton(
    action: &'static str,
    icon: IconName,
    pressed: Option<bool>,
    on_press: EventHandler<()>,
) -> Element {
    let label = use_translator().tr(&format!("object-bar-{action}"));
    rsx! {
        button {
            r#type: "button",
            class: "icon-button icon-button--small object-bar__action",
            title: label.clone(),
            aria_label: label,
            aria_pressed: pressed.map(|on| on.to_string()),
            "data-action": action,
            onclick: move |_| on_press.call(()),
            Icon { name: icon }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Translator;

    #[component]
    fn Buttons() -> Element {
        rsx! { ArrangeButtons { on_arrange: |_| {} } }
    }

    #[test]
    fn arrange_buttons_carry_name_and_shortcut() {
        let mut dom = VirtualDom::new(Buttons);
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        for label in [
            "Espelhar na horizontal (X)",
            "Espelhar na vertical (Y)",
            "Trazer para frente (])",
            "Enviar para trás ([)",
        ] {
            let named = format!("aria-label=\"{label}\"");
            assert!(html.contains(&named), "{label}: {html}");
        }
        assert!(!html.contains("aria-pressed"), "{html}");
    }
}
