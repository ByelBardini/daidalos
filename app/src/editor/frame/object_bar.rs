//! A barra "Próximo objeto" sobre o viewport (tela `#objeto-colocando`): o
//! giro e a escala que a roda muda e os botões de espelhar.

use daidalos_core::document::{ObjectScale, Rotation};
use dioxus::prelude::*;

use crate::components::{Icon, IconName};
use crate::editor::object_placing::Mirror;
use crate::i18n::use_translator;

/// A barra do objeto. `flipped` é (horizontal, vertical); o clique num botão
/// de espelho avisa o eixo. `mixed` é (giro, escala) diferentes entre os
/// selecionados; com `on_arrange` (`true` = para a frente), `on_duplicate` e
/// `on_delete` (a barra da seleção), os botões de ordem, Duplicar e Apagar.
/// `tint_row` (a tinta) e `second_row` (a luz da seleção) vão em linhas de
/// baixo. O mouse, a roda e as setas ficam na barra (não colocam, não
/// aproximam nem movem o mapa).
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::ObjectBar;
/// use daidalos_app::i18n::Translator;
/// use daidalos_core::document::{ObjectScale, Rotation};
/// use dioxus::prelude::*;
///
/// fn bar() -> Element {
///     rsx! {
///         ObjectBar {
///             title: "Próximo objeto",
///             rotation: Rotation::default(),
///             scale: ObjectScale::DEFAULT,
///             flipped: (false, false),
///             on_mirror: |_| {},
///         }
///     }
/// }
/// # let mut dom = VirtualDom::new(bar);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("100 %"));
/// ```
#[component]
pub fn ObjectBar(
    title: String,
    rotation: Rotation,
    scale: ObjectScale,
    flipped: (bool, bool),
    on_mirror: EventHandler<Mirror>,
    #[props(default)] mixed: (bool, bool),
    on_duplicate: Option<EventHandler<()>>,
    on_delete: Option<EventHandler<()>>,
    on_arrange: Option<EventHandler<bool>>,
    tint_row: Option<Element>,
    second_row: Option<Element>,
) -> Element {
    let translator = use_translator();
    let shown = |differs: bool, text: String| if differs { "—".to_owned() } else { text };
    let degrees = shown(mixed.0, format!("{:.0}°", rotation.degrees()));
    let percent = shown(mixed.1, format!("{:.0} %", scale.get() * 100.0));
    let class = if tint_row.is_some() || second_row.is_some() {
        "style-bar object-bar object-bar--stacked"
    } else {
        "style-bar object-bar"
    };
    rsx! {
        div {
            class,
            role: "toolbar",
            aria_label: title.clone(),
            onmousedown: move |event| event.stop_propagation(),
            onmousemove: move |event| event.stop_propagation(),
            ondoubleclick: move |event| event.stop_propagation(),
            onwheel: move |event| event.stop_propagation(),
            onkeydown: move |event| {
                let arrows = [Key::ArrowLeft, Key::ArrowRight, Key::ArrowUp, Key::ArrowDown];
                if arrows.contains(&event.key()) {
                    event.stop_propagation();
                }
            },
            div { class: "object-bar__row",
                span { class: "style-bar__title", "{title}" }
                span { class: "style-bar__divider" }
                div { class: "style-bar__group",
                    span { class: "style-bar__label", {translator.tr("object-bar-rotation")} }
                    span { class: "object-bar__value", {degrees} }
                    span { class: "style-bar__label", {translator.tr("object-bar-scale")} }
                    span { class: "object-bar__value", {percent} }
                }
                span { class: "style-bar__divider" }
                MirrorButtons { flipped, on_mirror }
                if let Some(on_arrange) = on_arrange {
                    span { class: "style-bar__divider" }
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
                if on_duplicate.is_some() || on_delete.is_some() {
                    span { class: "style-bar__divider" }
                }
                if let Some(on_duplicate) = on_duplicate {
                    ActionButton { action: "duplicate", icon: IconName::Copy, on_press: on_duplicate }
                }
                if let Some(on_delete) = on_delete {
                    ActionButton { action: "delete", icon: IconName::Trash, on_press: on_delete }
                }
            }
            {tint_row}
            {second_row}
        }
    }
}

#[component]
fn MirrorButtons(flipped: (bool, bool), on_mirror: EventHandler<Mirror>) -> Element {
    rsx! {
        ActionButton {
            action: "mirror-horizontal",
            icon: IconName::FlipHorizontal,
            pressed: flipped.0,
            on_press: move |()| on_mirror.call(Mirror::Horizontal),
        }
        ActionButton {
            action: "mirror-vertical",
            icon: IconName::FlipVertical,
            pressed: flipped.1,
            on_press: move |()| on_mirror.call(Mirror::Vertical),
        }
    }
}

/// Botão só com ícone; o nome e o atalho ficam na dica e no leitor de tela.
#[component]
fn ActionButton(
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
    fn Turned() -> Element {
        rsx! {
            ObjectBar {
                title: "Próximo objeto",
                rotation: Rotation::new(15.0).expect("finite"),
                scale: ObjectScale::new(1.1).expect("in range"),
                flipped: (true, false),
                on_mirror: |_| {},
            }
        }
    }

    #[test]
    fn shows_turn_scale_and_which_mirror_is_on() {
        let mut dom = VirtualDom::new(Turned);
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        for text in ["Próximo objeto", "Giro", ">15°<", "Escala", ">110 %<"] {
            assert!(html.contains(text), "{text}: {html}");
        }
        for button in [
            "aria-label=\"Espelhar na horizontal (X)\" aria-pressed=\"true\"",
            "aria-label=\"Espelhar na vertical (Y)\" aria-pressed=\"false\"",
        ] {
            assert!(html.contains(button), "{button}: {html}");
        }
        assert!(!html.contains("data-action=\"to-front\""), "{html}");
    }
}
