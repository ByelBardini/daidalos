//! O cartão da nota, só a apresentação: o texto, os ícones, as cores e os
//! botões. Onde ele fica e o que cada evento faz é da tela
//! (`routes::editor`).

use std::fmt::Write as _;

use daidalos_core::document::{Color, Note, NoteIcon, NoteText, OutlineStep};
use dioxus::prelude::*;

use super::color_popover::ColorPopover;
use crate::components::TextButton;
use crate::editor::note_draft::excess_chars;
use crate::i18n::{MessageArg, use_translator};

/// A largura do cartão no `theme.css`; a tela a usa para posicioná-lo.
pub(crate) const NOTE_CARD_WIDTH_PX: f32 = 288.0;

/// As amostras de cor do cartão e a chave do nome de cada uma.
const SWATCHES: [(Color, &str); 6] = [
    (Color::rgb(0xd8, 0xb2, 0x5a), "editor-note-color-gold"),
    (Color::rgb(0xd9, 0x57, 0x3b), "editor-note-color-red"),
    (Color::rgb(0x8f, 0xae, 0x6b), "editor-note-color-green"),
    (Color::rgb(0x7f, 0xa3, 0xc4), "editor-note-color-blue"),
    (Color::rgb(0xa9, 0x8b, 0xbd), "editor-note-color-purple"),
    (Color::rgb(0xf1, 0xea, 0xdb), "editor-note-color-bone"),
];

/// O que o mestre fez no cartão.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum NoteCardEvent {
    /// O campo passou a ter este texto.
    Typed(String),
    /// O foco saiu do campo.
    Left,
    /// "Fechar" ou Ctrl+Enter.
    Close,
    /// Esc no campo.
    Discard,
    /// "Apagar nota".
    Remove,
    Icon(NoteIcon),
    Color(Color),
}

/// O cartão da nota `note`, de número `number`, com `text` no campo, o canto
/// em `corner` (pixels do viewport). Com `focus`, o campo pede o foco ao
/// montar e avisa por `on_focused`; a altura medida vai a `on_height`.
#[component]
pub(crate) fn NoteCard(
    number: u32,
    note: Note,
    text: String,
    corner: (f32, f32),
    focus: bool,
    on_focused: EventHandler<()>,
    on_height: EventHandler<f64>,
    on_event: EventHandler<NoteCardEvent>,
) -> Element {
    let translator = use_translator();
    let title = translator.tr_with("editor-note-card-title", &[("number", number.into())]);
    let excess = excess_chars(&text);
    let (left, top) = corner;
    rsx! {
        div {
            class: "note-card",
            role: "dialog",
            aria_label: title.clone(),
            style: "left: {left}px; top: {top}px",
            onresize: move |event| {
                // No desktop o `resize` sobe a árvore: o viewport tomaria o
                // tamanho do cartão e desenharia o grid só num canto.
                event.stop_propagation();
                if let Ok(size) = event.get_border_box_size() {
                    on_height.call(size.height);
                }
            },
            // O cartão fica dentro do viewport: sem isto o clique poria uma
            // nota por baixo e a roda daria zoom.
            onmousedown: move |event| event.stop_propagation(),
            // O viewport lê as coordenadas do elemento, que aqui seriam as do cartão.
            onmousemove: move |event| event.stop_propagation(),
            ondoubleclick: move |event| event.stop_propagation(),
            onwheel: move |event| event.stop_propagation(),
            oncontextmenu: move |event| event.stop_propagation(),
            div { class: "note-card__title",
                span { "{title}" }
                TextButton {
                    label: translator.tr("editor-note-card-close"),
                    onclick: move |_| on_event.call(NoteCardEvent::Close),
                }
            }
            NoteTextField { text: text.clone(), invalid: excess > 0, focus, on_focused, on_event }
            if excess > 0 {
                p { class: "note-card__error", role: "alert",
                    {translator.tr_with("editor-note-card-too-long", &[
                        ("max", count_arg(NoteText::MAX_CHARS)),
                        ("excess", count_arg(excess)),
                    ])}
                }
            }
            IconChoices { current: note.icon, on_event }
            ColorChoices { current: note.color, on_event }
            div { class: "note-card__foot",
                TextButton {
                    label: translator.tr("editor-note-card-delete"),
                    destructive: true,
                    onclick: move |_| on_event.call(NoteCardEvent::Remove),
                }
                CharCount { length: text.chars().count() }
            }
        }
    }
}

/// O número como argumento do Fluent, que o escreve em pt-BR ("2.134").
fn count_arg(count: usize) -> MessageArg {
    MessageArg::from(u32::try_from(count).unwrap_or(u32::MAX))
}

#[component]
fn CharCount(length: usize) -> Element {
    let translator = use_translator();
    let class = if length > NoteText::MAX_CHARS {
        "note-card__count note-card__count--over"
    } else {
        "note-card__count"
    };
    let count = translator.tr_with(
        "editor-note-card-count",
        &[
            ("length", count_arg(length)),
            ("max", count_arg(NoteText::MAX_CHARS)),
        ],
    );
    rsx! { span { class, "{count}" } }
}

/// O campo do texto. As teclas param nele: N, V, Del, espaço e Ctrl+Z são do
/// campo, não atalhos do editor.
#[component]
fn NoteTextField(
    text: String,
    invalid: bool,
    focus: bool,
    on_focused: EventHandler<()>,
    on_event: EventHandler<NoteCardEvent>,
) -> Element {
    let translator = use_translator();
    rsx! {
        textarea {
            class: "note-card__text",
            aria_label: translator.tr("editor-note-card-text"),
            aria_invalid: invalid.to_string(),
            "data-focus": focus.to_string(),
            value: text,
            onmounted: move |event| async move {
                if !focus {
                    return;
                }
                if let Err(error) = event.set_focus(true).await {
                    tracing::warn!(?error, "note text did not take the focus");
                }
                on_focused.call(());
            },
            oninput: move |event: FormEvent| on_event.call(NoteCardEvent::Typed(event.value())),
            onblur: move |_| on_event.call(NoteCardEvent::Left),
            onkeydown: move |event: KeyboardEvent| {
                event.stop_propagation();
                if let Some(action) = field_key(&event.key(), event.modifiers()) {
                    event.prevent_default();
                    on_event.call(action);
                }
            },
        }
    }
}

/// O que a tecla faz no cartão; `None` é do campo.
fn field_key(key: &Key, modifiers: Modifiers) -> Option<NoteCardEvent> {
    match key {
        Key::Escape => Some(NoteCardEvent::Discard),
        Key::Enter if modifiers.ctrl() => Some(NoteCardEvent::Close),
        _ => None,
    }
}

const fn icon_key(icon: NoteIcon) -> &'static str {
    match icon {
        NoteIcon::Note => "editor-note-icon-note",
        NoteIcon::Danger => "editor-note-icon-danger",
        NoteIcon::Treasure => "editor-note-icon-treasure",
        NoteIcon::Enemy => "editor-note-icon-enemy",
        NoteIcon::Secret => "editor-note-icon-secret",
        NoteIcon::Key => "editor-note-icon-key",
    }
}

fn outline_path(steps: &[OutlineStep]) -> String {
    let mut path = String::new();
    for step in steps {
        // Escrever numa String não falha.
        let _ = match step {
            OutlineStep::MoveTo { x, y } => write!(path, "M{x} {y}"),
            OutlineStep::LineTo { x, y } => write!(path, "L{x} {y}"),
            OutlineStep::Close => write!(path, "Z"),
        };
    }
    path
}

#[component]
fn IconChoices(current: NoteIcon, on_event: EventHandler<NoteCardEvent>) -> Element {
    let translator = use_translator();
    rsx! {
        div { class: "note-card__row",
            for icon in NoteIcon::ALL {
                button {
                    key: "{icon:?}",
                    class: "note-card__icon",
                    r#type: "button",
                    title: translator.tr(icon_key(icon)),
                    aria_label: translator.tr(icon_key(icon)),
                    aria_pressed: (icon == current).to_string(),
                    onclick: move |_| on_event.call(NoteCardEvent::Icon(icon)),
                    svg {
                        width: "18",
                        height: "18",
                        view_box: "0 0 24 24",
                        fill: "none",
                        stroke: "currentColor",
                        stroke_width: "1.75",
                        stroke_linejoin: "round",
                        stroke_linecap: "round",
                        path { d: outline_path(icon.outline()) }
                    }
                }
            }
        }
    }
}

/// As 6 amostras e o "Outra cor", que abre o seletor sem a aba Textura.
#[component]
fn ColorChoices(current: Color, on_event: EventHandler<NoteCardEvent>) -> Element {
    let translator = use_translator();
    let mut open = use_signal(|| false);
    let custom = !SWATCHES.iter().any(|(color, _)| *color == current);
    rsx! {
        div { class: "note-card__row",
            for (color, key) in SWATCHES {
                button {
                    key: "{key}",
                    class: "note-card__swatch",
                    r#type: "button",
                    style: "background-color: {color.to_hex()}",
                    title: translator.tr(key),
                    aria_label: translator.tr(key),
                    aria_pressed: (color == current).to_string(),
                    onclick: move |_| on_event.call(NoteCardEvent::Color(color)),
                }
            }
            span { class: "note-card__custom",
                button {
                    class: "note-card__swatch note-card__swatch--custom",
                    r#type: "button",
                    style: if custom { format!("background-color: {}", current.to_hex()) },
                    title: translator.tr("editor-note-color-other"),
                    aria_label: translator.tr("editor-note-color-other"),
                    aria_pressed: custom.to_string(),
                    aria_haspopup: "dialog",
                    aria_expanded: open().to_string(),
                    onclick: move |_| open.toggle(),
                    if !custom {
                        "+"
                    }
                }
                if open() {
                    ColorPopover {
                        label: translator.tr("editor-note-color-other"),
                        color: current,
                        on_pick: move |color| on_event.call(NoteCardEvent::Color(color)),
                        on_close: move |()| open.set(false),
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_discards_and_only_ctrl_enter_closes() {
        let cases = [
            (
                Key::Escape,
                Modifiers::empty(),
                Some(NoteCardEvent::Discard),
            ),
            (Key::Enter, Modifiers::CONTROL, Some(NoteCardEvent::Close)),
            (Key::Enter, Modifiers::empty(), None),
            (Key::Enter, Modifiers::SHIFT, None),
            (Key::Delete, Modifiers::empty(), None),
        ];
        for (key, modifiers, expected) in cases {
            assert_eq!(
                field_key(&key, modifiers),
                expected,
                "{key:?} {modifiers:?}"
            );
        }
    }
}
