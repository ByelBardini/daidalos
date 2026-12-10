//! A seção "Iluminação do mapa" abaixo de Camadas (telas
//! `#iluminacao-desligada` e `#luz-colocando`): a chave, os atalhos de
//! ambiente, a escuridão e a cor. O painel só emite os [`LightingSettings`]
//! novos; quem o monta os grava por `SetLighting` (undo/redo).

use daidalos_core::document::{Ambient, Color, Darkness, LightingSettings};
use dioxus::prelude::*;

use super::color_popover::ColorPopover;
use crate::components::{CheckboxField, PanelSection};
use crate::i18n::{MessageArg, use_translator};

/// Um atalho de ambiente: a chave Fluent do nome, a cor e a escuridão em %.
struct Preset {
    key: &'static str,
    color: Color,
    percent: u8,
}

const PRESETS: [Preset; 4] = [
    Preset {
        key: "editor-lighting-day",
        color: Color::rgb(0xff, 0xff, 0xff),
        percent: 0,
    },
    Preset {
        key: "editor-lighting-dusk",
        color: Color::rgb(0x6b, 0x3f, 0x2a),
        percent: 45,
    },
    Preset {
        key: "editor-lighting-night",
        color: Color::rgb(0x1b, 0x24, 0x40),
        percent: 70,
    },
    Preset {
        key: "editor-lighting-pitch",
        color: Color::rgb(0x00, 0x00, 0x00),
        percent: 100,
    },
];

/// A seção com a iluminação `settings`. Cada ação entrega os valores novos
/// inteiros a `on_change`, só quando algo mudou; a escuridão, ao soltar o
/// controle. `disabled` (salvamento parado) trava tudo.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::LightingPanel;
/// use daidalos_app::i18n::Translator;
/// use daidalos_core::document::LightingSettings;
/// use dioxus::prelude::*;
///
/// fn panel() -> Element {
///     rsx! { LightingPanel { settings: LightingSettings::default(), on_change: |_| {} } }
/// }
/// # let mut dom = VirtualDom::new(panel);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Iluminar o mapa"));
/// ```
#[component]
pub fn LightingPanel(
    settings: LightingSettings,
    #[props(default)] disabled: bool,
    on_change: EventHandler<LightingSettings>,
) -> Element {
    let translator = use_translator();
    let change = use_callback(move |next: LightingSettings| on_change.call(next));
    let toggle = move |enabled| {
        change.call(LightingSettings {
            enabled,
            ..settings
        });
    };
    let ambient = settings.ambient;
    let set_ambient = move |next: Ambient| {
        if next != ambient {
            change.call(LightingSettings {
                ambient: next,
                ..settings
            });
        }
    };
    rsx! {
        PanelSection { title: translator.tr("editor-panel-lighting"),
            div { class: "lighting-panel",
                CheckboxField {
                    checked: settings.enabled,
                    label: translator.tr("editor-lighting-enable"),
                    disabled,
                    onchange: toggle,
                }
                if settings.enabled {
                    AmbientPresets { ambient, disabled, on_pick: set_ambient }
                    DarknessControl { ambient, disabled, on_pick: set_ambient }
                    AmbientColor { ambient, disabled, on_pick: set_ambient }
                } else {
                    p { class: "lighting-panel__note", {translator.tr("editor-lighting-off-note")} }
                }
            }
        }
    }
}

/// Dia, Entardecer, Noite e Breu; marcado o que tem a mesma cor e escuridão.
#[component]
fn AmbientPresets(ambient: Ambient, disabled: bool, on_pick: EventHandler<Ambient>) -> Element {
    let translator = use_translator();
    rsx! {
        div {
            class: "segmented lighting-panel__presets",
            role: "radiogroup",
            aria_label: translator.tr("editor-lighting-presets"),
            for preset in PRESETS {
                if let Some(darkness) = percent_darkness(preset.percent) {
                    button {
                        key: "{preset.key}",
                        class: "segmented__option",
                        r#type: "button",
                        role: "radio",
                        disabled,
                        aria_checked: (ambient == Ambient { color: preset.color, darkness }).to_string(),
                        onclick: move |_| on_pick.call(Ambient { color: preset.color, darkness }),
                        {translator.tr(preset.key)}
                    }
                }
            }
        }
    }
}

/// A escuridão em %: o número acompanha o arraste, o valor sai ao soltar.
#[component]
fn DarknessControl(ambient: Ambient, disabled: bool, on_pick: EventHandler<Ambient>) -> Element {
    let translator = use_translator();
    let mut dragging = use_signal(|| None::<u8>);
    let shown = dragging().unwrap_or_else(|| darkness_percent(ambient.darkness));
    let label = translator.tr("editor-lighting-darkness");
    rsx! {
        div { class: "lighting-panel__row",
            span { "{label}" }
            input {
                class: "slider",
                r#type: "range",
                min: "0",
                max: "100",
                step: "1",
                disabled,
                value: "{shown}",
                style: "--slider-fill: {shown}%",
                aria_label: label.clone(),
                oninput: move |event: FormEvent| dragging.set(event.value().parse().ok()),
                onchange: move |event: FormEvent| {
                    dragging.set(None);
                    let darkness = event.value().parse().ok().and_then(percent_darkness);
                    if let Some(darkness) = darkness {
                        on_pick.call(Ambient { darkness, ..ambient });
                    }
                },
                // As setas mudam o valor aqui; na moldura moveriam a vista.
                onkeydown: move |event: KeyboardEvent| event.stop_propagation(),
            }
            span { class: "slider__value mono",
                {translator.tr_with("editor-lighting-darkness-value", &[("percent", MessageArg::from(f64::from(shown)))])}
            }
        }
    }
}

/// A amostra da cor do ambiente, que abre o seletor.
#[component]
fn AmbientColor(ambient: Ambient, disabled: bool, on_pick: EventHandler<Ambient>) -> Element {
    let translator = use_translator();
    let mut open = use_signal(|| false);
    let hex = ambient.color.to_hex();
    rsx! {
        div { class: "lighting-panel__row lighting-panel__color",
            span { {translator.tr("editor-lighting-color")} }
            button {
                class: "style-swatch",
                r#type: "button",
                disabled,
                style: "background-color: {hex}",
                aria_label: translator.tr_with("editor-lighting-color-of", &[("hex", MessageArg::from(hex.as_str()))]),
                aria_haspopup: "dialog",
                aria_expanded: open().to_string(),
                onclick: move |_| open.toggle(),
            }
            if open() && !disabled {
                ColorPopover {
                    label: translator.tr("editor-lighting-color"),
                    color: ambient.color,
                    on_pick: move |color| on_pick.call(Ambient { color, ..ambient }),
                    on_close: move |()| open.set(false),
                }
            }
        }
    }
}

/// A escuridão no inteiro de 0–100 mais próximo.
fn darkness_percent(darkness: Darkness) -> u8 {
    let percent = darkness.get() * 100.0;
    (0..=100_u8)
        .find(|candidate| (f32::from(*candidate) - percent).abs() <= 0.5)
        .unwrap_or(100)
}

fn percent_darkness(percent: u8) -> Option<Darkness> {
    Darkness::new(f32::from(percent) / 100.0).ok()
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;
    use crate::i18n::Translator;
    use crate::routes::library::fixtures::dom_events::{mount, mouse};

    #[derive(Clone, Default)]
    struct SettingsLog(Rc<RefCell<Vec<LightingSettings>>>);

    impl PartialEq for SettingsLog {
        fn eq(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.0, &other.0)
        }
    }

    #[component]
    fn Logged(log: SettingsLog, settings: LightingSettings, disabled: bool) -> Element {
        let sink = log.0.clone();
        rsx! {
            LightingPanel { settings, disabled, on_change: move |next| sink.borrow_mut().push(next) }
        }
    }

    fn night(enabled: bool) -> LightingSettings {
        LightingSettings {
            enabled,
            ambient: Ambient::default(),
        }
    }

    fn panel(settings: LightingSettings, disabled: bool) -> (VirtualDom, SettingsLog) {
        let log = SettingsLog::default();
        let props = LoggedProps {
            log: log.clone(),
            settings,
            disabled,
        };
        let dom = VirtualDom::new_with_props(Logged, props);
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        (dom, log)
    }

    fn render(settings: LightingSettings, disabled: bool) -> String {
        let (mut dom, _) = panel(settings, disabled);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn checked_preset(html: &str) -> Vec<&str> {
        html.split("<button")
            .filter(|piece| piece.contains("aria-checked=\"true\""))
            .filter_map(|piece| piece.split_once('>')?.1.split('<').next())
            .collect()
    }

    #[test]
    fn turned_off_shows_the_switch_and_the_note_only() {
        let html = render(night(false), false);
        assert!(html.contains("Iluminação do mapa"), "{html}");
        assert!(html.contains("Iluminar o mapa"), "{html}");
        assert!(
            html.contains(
                "Desligada: o mapa aparece sem luz nem sombra. As luzes e áreas ficam guardadas."
            ),
            "{html}"
        );
        for absent in ["Noite", "Escuridão", "Cor do ambiente"] {
            assert!(!html.contains(absent), "{absent}: {html}");
        }
    }

    #[test]
    fn turned_on_shows_presets_darkness_and_color() {
        let html = render(night(true), false);
        for present in ["Dia", "Entardecer", "Noite", "Breu", "Escuridão", "70 %"] {
            assert!(html.contains(present), "{present}: {html}");
        }
        assert!(html.contains("Cor do ambiente: #1b2440"), "{html}");
        assert!(!html.contains("Desligada:"), "{html}");
        assert_eq!(checked_preset(&html), ["Noite"]);
    }

    #[test]
    fn a_preset_is_marked_only_when_color_and_darkness_match() {
        let mut settings = night(true);
        settings.ambient.darkness = Darkness::new(0.45).expect("in range");
        assert_eq!(checked_preset(&render(settings, false)), Vec::<&str>::new());
        settings.ambient.color = Color::rgb(0x6b, 0x3f, 0x2a);
        assert_eq!(checked_preset(&render(settings, false)), ["Entardecer"]);
    }

    #[test]
    fn a_preset_click_gives_its_ambient_and_the_marked_one_gives_nothing() {
        let (mut dom, log) = panel(night(true), false);
        let listeners = mount(&mut dom);
        // Os 4 atalhos são os primeiros botões com clique, na ordem.
        let buttons = listeners.of("click");
        mouse(&dom, "click", buttons[2]);
        assert!(log.0.borrow().is_empty());
        mouse(&dom, "click", buttons[3]);
        let sent = log.0.borrow().clone();
        assert_eq!(sent.len(), 1);
        assert!(sent[0].enabled);
        assert_eq!(sent[0].ambient.color, Color::rgb(0, 0, 0));
        assert!((sent[0].ambient.darkness.get() - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_stopped_save_disables_every_control() {
        let html = render(night(true), true);
        // chave, 4 atalhos, controle e amostra
        assert_eq!(html.matches(" disabled").count(), 7, "{html}");
        assert!(!render(night(true), false).contains(" disabled"));
    }

    #[test]
    fn percent_round_trips_through_darkness() {
        for percent in [0, 45, 70, 100] {
            let darkness = percent_darkness(percent).expect("in range");
            assert_eq!(darkness_percent(darkness), percent);
        }
        assert!(percent_darkness(101).is_none());
    }
}
