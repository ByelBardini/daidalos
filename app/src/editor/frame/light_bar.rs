//! A barra da luz sobre o viewport (tela `#luz-colocando`): raio, suavidade,
//! intensidade e cor. Serve à próxima luz e, na seleção, às escolhidas: cada
//! controle entrega só o valor que mudou ([`LightEdit`]).

use daidalos_core::document::{Color, LightIntensity, LightRadius, LightSoftness, LightSource};
use dioxus::prelude::*;

use super::bar_number::BarNumber;
use super::bar_slider::{BarSlider, Track};
use super::color_popover::ColorPopover;
use crate::editor::light_selection::{LightEdit, LightMix};
use crate::i18n::number::{format_number, natural_fraction_digits};
use crate::i18n::{MessageArg, Translator, use_translator};

/// Qual número da luz um controle muda.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Knob {
    /// Raio, em células.
    Radius,
    /// Suavidade, em %.
    Softness,
    /// Intensidade, em %.
    Intensity,
}

impl Knob {
    const ALL: [Self; 3] = [Self::Radius, Self::Softness, Self::Intensity];

    /// A faixa do controle e o valor dele em `source`.
    fn track(self, translator: &Translator, source: LightSource) -> Track {
        let (key, min, max, step, value) = match self {
            Self::Radius => ("light-bar-radius", 0.5, 40.0, 0.5, source.radius.get()),
            Self::Softness => {
                let percent = source.softness.get() * 100.0;
                ("light-bar-softness", 0.0, 100.0, 5.0, percent)
            }
            Self::Intensity => {
                let percent = source.intensity.get() * 100.0;
                ("light-bar-intensity", 5.0, 100.0, 5.0, percent)
            }
        };
        Track {
            label: translator.tr(key),
            min,
            max,
            step,
            value,
        }
    }

    /// A escolha de `value` no controle; fora da faixa do core, nenhuma.
    fn edit(self, value: f32) -> Option<LightEdit> {
        let edit = match self {
            Self::Radius => LightRadius::new(value).map(LightEdit::Radius),
            Self::Softness => LightSoftness::new(value / 100.0).map(LightEdit::Softness),
            Self::Intensity => LightIntensity::new(value / 100.0).map(LightEdit::Intensity),
        };
        edit.inspect_err(|error| tracing::warn!(%error, ?self, "light bar value refused"))
            .ok()
    }

    /// Se as selecionadas têm valores diferentes neste controle.
    const fn differs(self, mix: LightMix) -> bool {
        match self {
            Self::Radius => mix.radius,
            Self::Softness => mix.softness,
            Self::Intensity => mix.intensity,
        }
    }

    /// O número no campo ao lado do controle.
    fn shown(self, value: f32) -> String {
        let value = f64::from(value);
        if self == Self::Radius {
            return format_number(value, natural_fraction_digits(value, 1));
        }
        format_number(value.round(), 0)
    }

    /// A unidade depois do campo; o raio, em células, não tem.
    fn unit(self, translator: &Translator) -> Option<String> {
        (self != Self::Radius).then(|| translator.tr("bar-number-percent"))
    }
}

/// A barra com o título `title` e a luz `source`. Cada controle entrega o seu
/// valor a `on_change` ao ser solto (um gesto, um aviso); o que está marcado em
/// `mixed` mostra "—". `children` são as ações no fim da barra. O mouse, a roda
/// e as setas ficam nela.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::LightBar;
/// use daidalos_app::i18n::Translator;
/// use daidalos_core::document::LightSource;
/// use dioxus::prelude::*;
///
/// fn bar() -> Element {
///     rsx! { LightBar { title: "Próxima luz", source: LightSource::DEFAULT, on_change: |_| {} } }
/// }
/// # let mut dom = VirtualDom::new(bar);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Suavidade"));
/// ```
#[component]
pub fn LightBar(
    title: String,
    source: LightSource,
    on_change: EventHandler<LightEdit>,
    #[props(default)] mixed: LightMix,
    children: Element,
) -> Element {
    rsx! {
        div {
            class: "style-bar light-bar",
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
            span { class: "style-bar__title", "{title}" }
            span { class: "style-bar__divider" }
            LightControls { source, mixed, on_change }
            {children}
        }
    }
}

/// Os três controles e a cor, sem a barra em volta (a luz dos objetos usa os
/// mesmos).
#[component]
pub(super) fn LightControls(
    source: LightSource,
    mixed: LightMix,
    on_change: EventHandler<LightEdit>,
) -> Element {
    rsx! {
        for knob in Knob::ALL {
            KnobControl { key: "{knob:?}", knob, source, mixed: knob.differs(mixed), on_change }
        }
        LightColor { source, mixed: mixed.color, on_change }
    }
}

/// Um controle com nome e número; o número acompanha o arraste.
#[component]
fn KnobControl(
    knob: Knob,
    source: LightSource,
    mixed: bool,
    on_change: EventHandler<LightEdit>,
) -> Element {
    let translator = use_translator();
    let mut dragging = use_signal(|| None::<f32>);
    let mut track = knob.track(&translator, source);
    track.value = dragging().unwrap_or(track.value);
    let shown = if mixed && dragging().is_none() {
        String::new()
    } else {
        knob.shown(track.value)
    };
    let release = use_callback(move |value: f32| {
        dragging.set(None);
        let changes = |edit: &LightEdit| mixed || edit.apply(source) != source;
        if let Some(edit) = knob.edit(value).filter(changes) {
            on_change.call(edit);
        }
    });
    rsx! {
        div { class: "style-bar__group",
            span { class: "style-bar__label", "{track.label}" }
            BarSlider {
                track: track.clone(),
                on_slide: move |value| dragging.set(Some(value)),
                on_release: release,
            }
            BarNumber {
                track,
                shown,
                unit: knob.unit(&translator),
                on_commit: release,
            }
        }
    }
}

/// A amostra da cor da luz, que abre o seletor.
#[component]
fn LightColor(source: LightSource, mixed: bool, on_change: EventHandler<LightEdit>) -> Element {
    let translator = use_translator();
    let mut open = use_signal(|| false);
    let hex = if mixed {
        translator.tr("editor-shape-color-mixed")
    } else {
        source.color.to_hex()
    };
    let (class, style) = if mixed {
        ("style-swatch style-swatch--mixed", String::new())
    } else {
        ("style-swatch", format!("background-color: {hex}"))
    };
    let label = translator.tr_with(
        "light-bar-color-of",
        &[("hex", MessageArg::from(hex.as_str()))],
    );
    rsx! {
        span { class: "style-bar__color",
            button {
                class,
                r#type: "button",
                style,
                aria_label: label,
                aria_haspopup: "dialog",
                aria_expanded: open().to_string(),
                onclick: move |_| open.toggle(),
            }
            if open() {
                ColorPopover {
                    label: translator.tr("light-bar-color"),
                    color: source.color,
                    on_pick: move |color: Color| on_change.call(LightEdit::Color(color)),
                    on_close: move |()| open.set(false),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;
    use crate::routes::library::fixtures::dom_events::{Listeners, mount, type_text};

    #[derive(Clone, Default)]
    struct SourceLog(Rc<RefCell<Vec<LightEdit>>>);

    impl PartialEq for SourceLog {
        fn eq(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.0, &other.0)
        }
    }

    #[component]
    fn Logged(log: SourceLog) -> Element {
        let sink = log.0.clone();
        rsx! {
            LightBar {
                title: "Próxima luz",
                source: LightSource::DEFAULT,
                on_change: move |next| sink.borrow_mut().push(next),
            }
        }
    }

    fn bar() -> (VirtualDom, Listeners, SourceLog) {
        let log = SourceLog::default();
        let mut dom = VirtualDom::new_with_props(Logged, LoggedProps { log: log.clone() });
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        let listeners = mount(&mut dom);
        (dom, listeners, log)
    }

    #[test]
    fn shows_the_title_the_three_controls_and_the_color() {
        let (dom, _, _) = bar();
        let html = dioxus_ssr::render(&dom);
        for present in [
            "Próxima luz",
            "Raio",
            "Suavidade",
            "Intensidade",
            r#"aria-label="Raio: valor" value="4""#,
            r#"aria-label="Suavidade: valor" value="50""#,
            r#"aria-label="Intensidade: valor" value="90""#,
            "Cor da luz: #ffd9a0",
        ] {
            assert!(html.contains(present), "{present}: {html}");
        }
    }

    #[test]
    fn dragging_shows_the_number_and_reports_nothing_until_released() {
        let (mut dom, listeners, log) = bar();
        let radius = listeners.with_attr("aria-label", "Raio");
        type_text(&dom, radius, "12.5");
        dom.render_immediate_to_vec();
        assert!(log.0.borrow().is_empty());
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains(r#"aria-label="Raio: valor" value="12,5""#),
            "{html}"
        );
    }

    fn applied(knob: Knob, value: f32) -> LightSource {
        let edit = knob.edit(value).expect("in range");
        edit.apply(LightSource::DEFAULT)
    }

    #[test]
    fn each_knob_changes_only_its_number() {
        let source = LightSource::DEFAULT;
        let radius = applied(Knob::Radius, 40.0);
        assert!((radius.radius.get() - 40.0).abs() < f32::EPSILON);
        let softness = applied(Knob::Softness, 0.0);
        assert!(softness.softness.get().abs() < f32::EPSILON);
        let intensity = applied(Knob::Intensity, 5.0);
        assert!((intensity.intensity.get() - 0.05).abs() < f32::EPSILON);
        assert_eq!(
            LightSource {
                radius: source.radius,
                ..radius
            },
            source
        );
    }

    #[test]
    fn a_value_out_of_the_core_range_is_no_choice() {
        assert_eq!(Knob::Radius.edit(41.0), None);
        assert_eq!(Knob::Intensity.edit(0.0), None);
    }

    #[component]
    fn Mixed() -> Element {
        let mixed = LightMix {
            radius: true,
            color: true,
            ..LightMix::default()
        };
        rsx! {
            LightBar {
                title: "2 luzes selecionadas",
                source: LightSource::DEFAULT,
                mixed,
                on_change: |_| {},
            }
        }
    }

    #[test]
    fn values_that_differ_show_a_dash() {
        let mut dom = VirtualDom::new(Mixed);
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        for text in [
            r#"aria-label="Raio: valor" value="""#,
            r#"aria-label="Suavidade: valor" value="50""#,
            "style-swatch--mixed",
        ] {
            assert!(html.contains(text), "{text}: {html}");
        }
        assert!(
            !html.contains(r#"aria-label="Raio: valor" value="4""#),
            "{html}"
        );
    }
}
