//! O popover do grid (telas `#grid`, `#grid-cor` e `#grid-parado`): mostrar,
//! cor, opacidade, espessura, traço e "Restaurar padrão". Só emite
//! [`GridSettings`]; quem o monta os grava por comando (undo/redo).

use std::rc::Rc;

use daidalos_core::document::{GridLineStyle, GridSettings, GridThickness, Opacity};
use dioxus::prelude::*;

use super::bar_slider::{BarSlider, Track};
use super::color_popover::ColorPopover;
use crate::components::{CheckboxField, TextButton};
use crate::editor::history_keys::history_action;
use crate::i18n::{MessageArg, use_translator};

/// O popover do grid `settings`. Cada ação entrega os valores novos inteiros
/// a `on_change`, só quando algo mudou. O arraste de opacidade e espessura
/// entrega a prévia a `on_preview` e, ao soltar, `None` e a mudança.
/// `disabled` (salvamento parado) trava tudo. Esc e um clique fora entregam
/// `None` a `on_preview` e chamam `on_close`.
///
/// `settings` é o grid do documento, nunca o da prévia: soltar no mesmo valor
/// não entrega mudança.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::GridPopover;
/// use daidalos_app::i18n::Translator;
/// use daidalos_core::document::GridSettings;
/// use dioxus::prelude::*;
///
/// fn popover() -> Element {
///     rsx! {
///         GridPopover {
///             settings: GridSettings::default(),
///             on_preview: |_| {},
///             on_change: |_| {},
///             on_close: |()| {},
///         }
///     }
/// }
/// # let mut dom = VirtualDom::new(popover);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Grid do mapa"));
/// ```
#[component]
pub fn GridPopover(
    settings: GridSettings,
    #[props(default)] disabled: bool,
    on_preview: EventHandler<Option<GridSettings>>,
    on_change: EventHandler<GridSettings>,
    on_close: EventHandler<()>,
) -> Element {
    let translator = use_translator();
    let mut dialog = use_signal(|| None::<Rc<MountedData>>);
    // O controle que tinha o foco pode sumir ou travar; sem o foco de volta, o
    // Esc e os atalhos deixam de chegar aqui.
    let refocus = use_callback(move |()| focus_dialog(dialog()));
    let change = use_callback(move |next: GridSettings| {
        if next != settings {
            on_change.call(next);
        }
    });
    let close = use_callback(move |()| {
        on_preview.call(None);
        on_close.call(());
    });
    rsx! {
        div {
            class: "grid-popover__backdrop",
            aria_hidden: true.to_string(),
            onmousedown: move |event| {
                event.stop_propagation();
                close.call(());
            },
        }
        div {
            class: "grid-popover",
            role: "dialog",
            aria_label: translator.tr("editor-grid-title"),
            tabindex: "-1",
            onmounted: move |event| {
                dialog.set(Some(event.data()));
                focus_dialog(Some(event.data()));
            },
            onmousedown: move |event| event.stop_propagation(),
            onkeydown: move |event: KeyboardEvent| handle_key(&event, close),
            span { class: "grid-popover__title", {translator.tr("editor-grid-title")} }
            CheckboxField {
                checked: settings.visible,
                label: translator.tr("editor-grid-show"),
                disabled,
                onchange: move |visible| change.call(GridSettings { visible, ..settings }),
            }
            ColorRow { settings, disabled, on_pick: change, on_closed: refocus }
            AmountRow { amount: Amount::Opacity, settings, disabled, on_preview, on_change: change }
            AmountRow { amount: Amount::Thickness, settings, disabled, on_preview, on_change: change }
            StyleRow { settings, disabled, on_pick: change }
            ResetRow {
                settings,
                disabled,
                on_pick: move |next| {
                    change.call(next);
                    refocus.call(());
                },
            }
        }
    }
}

fn focus_dialog(dialog: Option<Rc<MountedData>>) {
    let Some(dialog) = dialog else {
        return;
    };
    spawn(async move {
        if let Err(error) = dialog.set_focus(true).await {
            tracing::warn!(?error, "grid popover did not take the focus");
        }
    });
}

/// Esc fecha; o histórico e o `#` seguem para o editor; o resto para aqui
/// (as setas movem os controles, não a vista).
fn handle_key(event: &KeyboardEvent, close: Callback<()>) {
    let key = event.key();
    if key == Key::Escape {
        event.stop_propagation();
        close.call(());
        return;
    }
    let for_editor = history_action(&key, event.modifiers()).is_some()
        || matches!(&key, Key::Character(text) if text == "#");
    if !for_editor {
        event.stop_propagation();
    }
}

/// A amostra da cor, que abre o seletor ao lado do popover.
#[component]
fn ColorRow(
    settings: GridSettings,
    disabled: bool,
    on_pick: EventHandler<GridSettings>,
    on_closed: EventHandler<()>,
) -> Element {
    let translator = use_translator();
    let mut picking = use_signal(|| false);
    let hex = settings.color.to_hex();
    rsx! {
        div { class: "grid-popover__row",
            span { {translator.tr("editor-grid-color")} }
            div { class: "grid-popover__color",
                button {
                    class: "style-swatch",
                    r#type: "button",
                    disabled,
                    style: "background-color: {hex}",
                    aria_label: translator.tr_with("editor-grid-color-of", &[("hex", MessageArg::from(hex.as_str()))]),
                    aria_haspopup: "dialog",
                    aria_expanded: picking().to_string(),
                    onclick: move |_| picking.toggle(),
                }
                if picking() && !disabled {
                    ColorPopover {
                        label: translator.tr("editor-grid-color-label"),
                        color: settings.color,
                        on_pick: move |color| on_pick.call(GridSettings { color, ..settings }),
                        on_close: move |()| {
                            picking.set(false);
                            on_closed.call(());
                        },
                    }
                }
            }
        }
    }
}

/// Os dois valores que se arrastam, em porcentagem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Amount {
    /// 0 a 100 % da linha.
    Opacity,
    /// 1 a 10 % da célula.
    Thickness,
}

impl Amount {
    fn keys(self) -> (&'static str, &'static str) {
        match self {
            Self::Opacity => ("editor-grid-opacity", "editor-grid-opacity-label"),
            Self::Thickness => ("editor-grid-thickness", "editor-grid-thickness-label"),
        }
    }

    fn track(self, label: String, value: f32) -> Track {
        let (min, max, step) = match self {
            Self::Opacity => (0.0, 100.0, 1.0),
            Self::Thickness => (1.0, 10.0, 0.5),
        };
        Track {
            label,
            min,
            max,
            step,
            value,
        }
    }

    fn percent(self, settings: GridSettings) -> f32 {
        let fraction = match self {
            Self::Opacity => settings.opacity.get(),
            Self::Thickness => settings.thickness.get(),
        };
        fraction * 100.0
    }

    /// `settings` com `percent` neste valor; `None` fora da faixa do documento.
    fn applied(self, settings: GridSettings, percent: f32) -> Option<GridSettings> {
        let fraction = percent / 100.0;
        Some(match self {
            Self::Opacity => GridSettings {
                opacity: Opacity::new(fraction).ok()?,
                ..settings
            },
            Self::Thickness => GridSettings {
                thickness: GridThickness::new(fraction).ok()?,
                ..settings
            },
        })
    }
}

/// Um valor em %: o número acompanha o arraste, a mudança sai ao soltar.
#[component]
fn AmountRow(
    amount: Amount,
    settings: GridSettings,
    disabled: bool,
    on_preview: EventHandler<Option<GridSettings>>,
    on_change: EventHandler<GridSettings>,
) -> Element {
    let translator = use_translator();
    let mut dragging = use_signal(|| None::<f32>);
    let shown = dragging().unwrap_or_else(|| amount.percent(settings));
    let (name_key, label_key) = amount.keys();
    rsx! {
        div { class: "grid-popover__row",
            span { {translator.tr(name_key)} }
            BarSlider {
                track: amount.track(translator.tr(label_key), shown),
                disabled,
                on_slide: move |percent| {
                    dragging.set(Some(percent));
                    on_preview.call(amount.applied(settings, percent));
                },
                on_release: move |percent| {
                    dragging.set(None);
                    on_preview.call(None);
                    if let Some(next) = amount.applied(settings, percent) {
                        on_change.call(next);
                    }
                },
            }
            span { class: "slider__value mono",
                {translator.tr_with("editor-grid-percent", &[("percent", MessageArg::from(f64::from(shown)))])}
            }
        }
    }
}

/// Linha | Pontilhado.
#[component]
fn StyleRow(
    settings: GridSettings,
    disabled: bool,
    on_pick: EventHandler<GridSettings>,
) -> Element {
    let translator = use_translator();
    let styles = [
        (GridLineStyle::Line, "editor-grid-line"),
        (GridLineStyle::Dotted, "editor-grid-dotted"),
    ];
    rsx! {
        div { class: "grid-popover__row",
            span { {translator.tr("editor-grid-style")} }
            div {
                class: "segmented",
                role: "radiogroup",
                aria_label: translator.tr("editor-grid-style-label"),
                for (style, key) in styles {
                    button {
                        key: "{key}",
                        class: "segmented__option",
                        r#type: "button",
                        role: "radio",
                        disabled,
                        aria_checked: (settings.style == style).to_string(),
                        onclick: move |_| on_pick.call(GridSettings { style, ..settings }),
                        {translator.tr(key)}
                    }
                }
            }
        }
    }
}

/// "Restaurar padrão": tudo menos o mostrar/ocultar.
#[component]
fn ResetRow(
    settings: GridSettings,
    disabled: bool,
    on_pick: EventHandler<GridSettings>,
) -> Element {
    let translator = use_translator();
    let standard = GridSettings {
        visible: settings.visible,
        ..GridSettings::default()
    };
    rsx! {
        div { class: "grid-popover__foot",
            TextButton {
                label: translator.tr("editor-grid-reset"),
                disabled: disabled || settings == standard,
                onclick: move |_| on_pick.call(standard),
            }
        }
    }
}

#[cfg(test)]
mod tests;
