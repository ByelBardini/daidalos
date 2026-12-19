//! A barra da porta e janela: Porta | Janela, "Aberta", os dois espelhos e os
//! desenhos do tipo; serve à próxima abertura e à selecionada.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use daidalos_core::document::{OpeningKind, OpeningSprite};
use dioxus::prelude::*;

use crate::components::{Icon, IconName};
use crate::editor::object_placing::Mirror;
use crate::editor::opening_placing::{OpeningChoice, OpeningEdit};
use crate::i18n::use_translator;
use crate::services::OpeningPack;

const KINDS: [(OpeningKind, &str); 2] = [
    (OpeningKind::Door, "editor-opening-door"),
    (OpeningKind::Window, "editor-opening-window"),
];

/// A chave Fluent do nome de um desenho.
const fn sprite_key(sprite: OpeningSprite) -> &'static str {
    match sprite {
        OpeningSprite::DoorWood => "editor-opening-sprite-door-wood",
        OpeningSprite::DoorReinforced => "editor-opening-sprite-door-reinforced",
        OpeningSprite::DoorDouble => "editor-opening-sprite-door-double",
        OpeningSprite::DoorGrate => "editor-opening-sprite-door-grate",
        OpeningSprite::WindowGlass => "editor-opening-sprite-window-glass",
        OpeningSprite::WindowBars => "editor-opening-sprite-window-bars",
        OpeningSprite::WindowShutter => "editor-opening-sprite-window-shutter",
    }
}

/// A barra com o título e a escolha `choice`. Os cliques nela não chegam ao
/// viewport.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::OpeningStyleBar;
/// use daidalos_app::editor::opening_placing::OpeningChoice;
/// use daidalos_app::i18n::Translator;
/// use dioxus::prelude::*;
///
/// fn bar() -> Element {
///     let choice = OpeningChoice::default();
///     rsx! { OpeningStyleBar { title: "Próxima abertura", choice, on_change: |_| {} } }
/// }
/// # let mut dom = VirtualDom::new(bar);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Janela"));
/// ```
#[component]
pub fn OpeningStyleBar(
    #[props(into)] title: String,
    choice: OpeningChoice,
    on_change: EventHandler<OpeningEdit>,
) -> Element {
    let translator = use_translator();
    rsx! {
        div {
            class: "style-bar object-bar object-bar--stacked",
            role: "toolbar",
            aria_label: translator.tr("editor-opening-bar"),
            onmousedown: move |event| event.stop_propagation(),
            onmousemove: move |event| event.stop_propagation(),
            ondoubleclick: move |event| event.stop_propagation(),
            onwheel: move |event| event.stop_propagation(),
            div { class: "object-bar__row",
                span { class: "style-bar__title", {title} }
                span { class: "style-bar__divider" }
                KindSwitch { kind: choice.kind(), on_change }
                if choice.kind() == OpeningKind::Door {
                    span { class: "style-bar__divider" }
                    OpenSwitch { open: choice.is_open(), on_change }
                }
                span { class: "style-bar__divider" }
                FlipButtons { flipped: choice.flipped(), on_change }
            }
            SpriteRow { choice, on_change }
        }
    }
}

#[component]
fn KindSwitch(kind: OpeningKind, on_change: EventHandler<OpeningEdit>) -> Element {
    let translator = use_translator();
    rsx! {
        div {
            class: "segmented",
            role: "radiogroup",
            aria_label: translator.tr("editor-opening-kind"),
            for (option, key) in KINDS {
                button {
                    key: "{key}",
                    class: "segmented__option",
                    r#type: "button",
                    role: "radio",
                    aria_checked: (option == kind).to_string(),
                    aria_label: translator.tr(key),
                    onclick: move |_| on_change.call(OpeningEdit::Kind(option)),
                    {translator.tr(key)}
                }
            }
        }
    }
}

#[component]
fn OpenSwitch(open: bool, on_change: EventHandler<OpeningEdit>) -> Element {
    let name = use_translator().tr("editor-opening-open");
    rsx! {
        button {
            class: "style-switch",
            r#type: "button",
            role: "switch",
            aria_checked: open.to_string(),
            aria_label: "{name}",
            onclick: move |_| on_change.call(OpeningEdit::Open(!open)),
            span { class: "style-switch__track", "aria-hidden": "true" }
            span { class: "style-switch__name", "{name}" }
        }
    }
}

#[component]
fn FlipButtons(flipped: (bool, bool), on_change: EventHandler<OpeningEdit>) -> Element {
    let translator = use_translator();
    let buttons = [
        (
            Mirror::Horizontal,
            "flip-hinge",
            IconName::FlipHorizontal,
            flipped.0,
        ),
        (
            Mirror::Vertical,
            "flip-side",
            IconName::FlipVertical,
            flipped.1,
        ),
    ];
    rsx! {
        for (axis, action, icon, pressed) in buttons {
            button {
                key: "{action}",
                r#type: "button",
                class: "icon-button icon-button--small object-bar__action",
                title: translator.tr(&format!("editor-opening-{action}")),
                aria_label: translator.tr(&format!("editor-opening-{action}")),
                aria_pressed: pressed.to_string(),
                "data-action": action,
                onclick: move |_| on_change.call(OpeningEdit::Flip(axis)),
                Icon { name: icon }
            }
        }
    }
}

/// As miniaturas dos desenhos do tipo escolhido.
#[component]
fn SpriteRow(choice: OpeningChoice, on_change: EventHandler<OpeningEdit>) -> Element {
    let translator = use_translator();
    let sprites = OpeningPack::all()
        .iter()
        .copied()
        .filter(|sprite| sprite.kind() == choice.kind());
    rsx! {
        div {
            class: "object-bar__row",
            role: "radiogroup",
            aria_label: translator.tr("editor-opening-sprites"),
            for sprite in sprites {
                button {
                    key: "{sprite_key(sprite)}",
                    class: "opening-sprite",
                    r#type: "button",
                    role: "radio",
                    aria_checked: (sprite == choice.sprite()).to_string(),
                    aria_label: translator.tr(sprite_key(sprite)),
                    title: translator.tr(sprite_key(sprite)),
                    onclick: move |_| on_change.call(OpeningEdit::Sprite(sprite)),
                    img {
                        src: "data:image/png;base64,{STANDARD.encode(OpeningPack::bytes(sprite))}",
                        alt: "",
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
