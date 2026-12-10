//! A segunda linha da barra da seleção de objetos (tela `#objeto-com-luz`):
//! "Emite luz", os controles da luz enquanto ligada e "Bloqueia luz".

use dioxus::prelude::*;

use super::light_bar::LightControls;
use crate::editor::object_selection::{ObjectLightEdit, ObjectLighting};
use crate::i18n::use_translator;

/// A linha da luz de `lighting`. Numa seleção mista a chave fica desligada com
/// "—", e ligar vale para todos.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::ObjectLightControls;
/// use daidalos_app::editor::object_selection::ObjectLighting;
/// use daidalos_app::i18n::Translator;
/// use dioxus::prelude::*;
///
/// fn row() -> Element {
///     rsx! { ObjectLightControls { lighting: ObjectLighting::of(&[]), on_change: |_| {} } }
/// }
/// # let mut dom = VirtualDom::new(row);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Emite luz"));
/// ```
#[component]
pub fn ObjectLightControls(
    lighting: ObjectLighting,
    on_change: EventHandler<ObjectLightEdit>,
) -> Element {
    let emits = lighting.emits;
    rsx! {
        div { class: "object-bar__row",
            LightSwitch {
                action: "emits-light",
                label: "object-light-emits",
                state: emits,
                on_toggle: move |on| on_change.call(ObjectLightEdit::Emits(on)),
            }
            if emits == Some(true) {
                LightControls {
                    source: lighting.source,
                    mixed: lighting.mixed,
                    on_change: move |edit| on_change.call(ObjectLightEdit::Light(edit)),
                }
            }
            span { class: "style-bar__divider" }
            LightSwitch {
                action: "blocks-light",
                label: "object-light-blocks",
                state: lighting.blocks,
                on_toggle: move |on| on_change.call(ObjectLightEdit::Blocks(on)),
            }
        }
    }
}

/// Interruptor com o nome; `state` `None` é a seleção mista.
#[component]
fn LightSwitch(
    action: &'static str,
    label: &'static str,
    state: Option<bool>,
    on_toggle: EventHandler<bool>,
) -> Element {
    let translator = use_translator();
    let on = state == Some(true);
    rsx! {
        div { class: "style-bar__group",
            button {
                class: "style-switch",
                r#type: "button",
                role: "switch",
                aria_checked: on.to_string(),
                "data-action": action,
                onclick: move |_| on_toggle.call(!on),
                span { class: "style-switch__track", aria_hidden: "true" }
                {translator.tr(label)}
            }
            if state.is_none() {
                span { class: "object-bar__mixed", "—" }
            }
        }
    }
}
