//! A barra "Próximo objeto" sobre o viewport (tela `#objeto-colocando`): o
//! giro e a escala que a roda muda e os botões de espelhar.

use daidalos_core::document::{ObjectScale, Rotation};
use dioxus::prelude::*;

use crate::editor::object_placing::Mirror;
use crate::i18n::use_translator;

/// A barra do objeto. `flipped` é (horizontal, vertical); o clique num botão
/// de espelho avisa o eixo. `mixed` é (giro, escala) diferentes entre os
/// selecionados; com `on_duplicate` e `on_delete` (a barra da seleção), os
/// botões Duplicar e Apagar. O mouse e a roda ficam na barra (não colocam nem
/// aproximam o mapa).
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
) -> Element {
    let translator = use_translator();
    let shown = |differs: bool, text: String| if differs { "—".to_owned() } else { text };
    let degrees = shown(mixed.0, format!("{:.0}°", rotation.degrees()));
    let percent = shown(mixed.1, format!("{:.0} %", scale.get() * 100.0));
    rsx! {
        div {
            class: "style-bar object-bar",
            role: "toolbar",
            aria_label: title.clone(),
            onmousedown: move |event| event.stop_propagation(),
            onmousemove: move |event| event.stop_propagation(),
            ondoubleclick: move |event| event.stop_propagation(),
            onwheel: move |event| event.stop_propagation(),
            span { class: "style-bar__title", "{title}" }
            span { class: "style-bar__divider" }
            div { class: "style-bar__group",
                span { class: "style-bar__label", {translator.tr("object-bar-rotation")} }
                span { class: "object-bar__value", {degrees} }
                span { class: "style-bar__label", {translator.tr("object-bar-scale")} }
                span { class: "object-bar__value", {percent} }
                MirrorButton { axis: Mirror::Horizontal, pressed: flipped.0, on_mirror }
                MirrorButton { axis: Mirror::Vertical, pressed: flipped.1, on_mirror }
                if let Some(on_duplicate) = on_duplicate {
                    ActionButton { action: "duplicate", on_press: on_duplicate }
                }
                if let Some(on_delete) = on_delete {
                    ActionButton { action: "delete", on_press: on_delete }
                }
            }
        }
    }
}

#[component]
fn ActionButton(action: &'static str, on_press: EventHandler<()>) -> Element {
    let translator = use_translator();
    rsx! {
        button {
            r#type: "button",
            class: "object-bar__action",
            "data-action": action,
            onclick: move |_| on_press.call(()),
            {translator.tr(&format!("object-bar-{action}"))}
        }
    }
}

#[component]
fn MirrorButton(axis: Mirror, pressed: bool, on_mirror: EventHandler<Mirror>) -> Element {
    let translator = use_translator();
    let key = match axis {
        Mirror::Horizontal => "object-bar-mirror-horizontal",
        Mirror::Vertical => "object-bar-mirror-vertical",
    };
    rsx! {
        button {
            r#type: "button",
            class: "object-bar__action",
            aria_pressed: "{pressed}",
            onclick: move |_| on_mirror.call(axis),
            {translator.tr(key)}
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
        assert!(html.contains("aria-pressed=\"true\">Espelhar H<"), "{html}");
        assert!(
            html.contains("aria-pressed=\"false\">Espelhar V<"),
            "{html}"
        );
    }
}
