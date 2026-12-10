//! A barra da área de luz sobre o viewport (tela `#area-desenhando`): a forma,
//! o efeito e, no "Ambiente", a escuridão e a cor. A forma é um grupo à parte
//! ([`AreaShapeChoice`]), que só a próxima área tem. Na seleção, cada controle
//! entrega só o valor que mudou ([`AreaEdit`]).

use daidalos_core::document::{Color, Darkness};
use dioxus::prelude::*;

use super::bar_number::BarNumber;
use super::bar_slider::{BarSlider, Track};
use super::color_popover::ColorPopover;
use super::light_bar::LightControls;
use crate::editor::area_drawing::{AreaEffectKind, AreaShape, AreaTint};
use crate::editor::light_selection::{AreaEdit, AreaMix};
use crate::i18n::number::format_number;
use crate::i18n::{MessageArg, use_translator};

/// A barra com o título `title` e o efeito `tint`. Cada escolha vai a
/// `on_change` (a escuridão, ao soltar o controle); o que está marcado em
/// `mixed` mostra "—" e, com os dois efeitos juntos, nenhum fica marcado.
/// `shapes` vem antes do efeito e `children` são as ações no fim da barra. O
/// mouse, a roda e as setas ficam nela.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::area_drawing::AreaTint;
/// use daidalos_app::editor::frame::AreaBar;
/// use daidalos_app::i18n::Translator;
/// use dioxus::prelude::*;
///
/// fn bar() -> Element {
///     rsx! { AreaBar { title: "Próxima área", tint: AreaTint::default(), on_change: |_| {} } }
/// }
/// # let mut dom = VirtualDom::new(bar);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Escuridão mágica"));
/// ```
#[component]
pub fn AreaBar(
    title: String,
    tint: AreaTint,
    on_change: EventHandler<AreaEdit>,
    #[props(default)] mixed: AreaMix,
    shapes: Option<Element>,
    children: Element,
) -> Element {
    rsx! {
        div {
            class: "style-bar area-bar",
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
            div { class: "area-bar__row",
                span { class: "style-bar__title", "{title}" }
                span { class: "style-bar__divider" }
                {shapes}
                EffectChoice { tint, mixed: mixed.kind, on_change }
                {children}
            }
            if !mixed.kind && tint.kind != AreaEffectKind::MagicDarkness {
                div { class: "area-bar__row", EffectControls { tint, mixed, on_change } }
            }
        }
    }
}

/// A chave Fluent do nome de cada efeito.
const fn effect_key(kind: AreaEffectKind) -> &'static str {
    match kind {
        AreaEffectKind::Ambient => "area-bar-ambient",
        AreaEffectKind::MagicDarkness => "area-bar-magic-darkness",
        AreaEffectKind::Light => "area-bar-light",
    }
}

/// Retângulo, Elipse ou Polígono.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::area_drawing::AreaShape;
/// use daidalos_app::editor::frame::AreaShapeChoice;
/// use daidalos_app::i18n::Translator;
/// use dioxus::prelude::*;
///
/// fn choice() -> Element {
///     rsx! { AreaShapeChoice { shape: AreaShape::Ellipse, on_pick: |_| {} } }
/// }
/// # let mut dom = VirtualDom::new(choice);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Elipse"));
/// ```
#[component]
pub fn AreaShapeChoice(shape: AreaShape, on_pick: EventHandler<AreaShape>) -> Element {
    let translator = use_translator();
    rsx! {
        div { class: "segmented", role: "radiogroup", aria_label: translator.tr("area-bar-shape"),
            for option in AreaShape::ALL {
                button {
                    key: "{option:?}",
                    class: "segmented__option",
                    r#type: "button",
                    role: "radio",
                    aria_checked: (option == shape).to_string(),
                    aria_label: translator.tr(option.drawing_tool().name_key()),
                    onclick: move |_| on_pick.call(option),
                    {translator.tr(option.drawing_tool().name_key())}
                }
            }
        }
    }
}

#[component]
fn EffectChoice(tint: AreaTint, mixed: bool, on_change: EventHandler<AreaEdit>) -> Element {
    let translator = use_translator();
    rsx! {
        div { class: "segmented", role: "radiogroup", aria_label: translator.tr("area-bar-effect"),
            for kind in AreaEffectKind::ALL {
                button {
                    key: "{kind:?}",
                    class: "segmented__option",
                    r#type: "button",
                    role: "radio",
                    aria_checked: (!mixed && kind == tint.kind).to_string(),
                    aria_label: translator.tr(effect_key(kind)),
                    onclick: move |_| {
                        if mixed || kind != tint.kind {
                            on_change.call(AreaEdit::Kind(kind));
                        }
                    },
                    {translator.tr(effect_key(kind))}
                }
            }
        }
    }
}

/// A segunda linha: escuridão e cor do "Ambiente", ou os controles da luz (os
/// mesmos de um ponto de luz).
#[component]
fn EffectControls(tint: AreaTint, mixed: AreaMix, on_change: EventHandler<AreaEdit>) -> Element {
    if tint.kind == AreaEffectKind::Light {
        return rsx! {
            LightControls {
                source: tint.glow,
                mixed: mixed.light,
                on_change: move |edit| on_change.call(AreaEdit::Light(edit)),
            }
        };
    }
    rsx! {
        DarknessKnob { tint, mixed: mixed.darkness, on_change }
        AreaColor { tint, mixed: mixed.color, on_change }
    }
}

/// A escuridão em %: o número acompanha o arraste, o valor sai ao soltar ou ao
/// confirmar o campo.
#[component]
fn DarknessKnob(tint: AreaTint, mixed: bool, on_change: EventHandler<AreaEdit>) -> Element {
    let translator = use_translator();
    let mut dragging = use_signal(|| None::<f32>);
    let value = dragging().unwrap_or_else(|| (tint.ambient.darkness.get() * 100.0).round());
    let track = Track {
        label: translator.tr("area-bar-darkness"),
        min: 0.0,
        max: 100.0,
        step: 5.0,
        value,
    };
    let shown = if mixed && dragging().is_none() {
        String::new()
    } else {
        format_number(f64::from(value), 0)
    };
    let release = use_callback(move |next: f32| {
        dragging.set(None);
        match Darkness::new(next / 100.0) {
            Ok(darkness) => {
                if mixed || darkness != tint.ambient.darkness {
                    on_change.call(AreaEdit::Darkness(darkness));
                }
            }
            Err(error) => tracing::warn!(%error, "area bar value refused"),
        }
    });
    rsx! {
        div { class: "style-bar__group",
            span { class: "style-bar__label", "{track.label}" }
            BarSlider {
                track: track.clone(),
                on_slide: move |next| dragging.set(Some(next)),
                on_release: release,
            }
            BarNumber {
                track,
                shown,
                unit: translator.tr("bar-number-percent"),
                on_commit: release,
            }
        }
    }
}

/// A amostra da cor do efeito, que abre o seletor.
#[component]
fn AreaColor(tint: AreaTint, mixed: bool, on_change: EventHandler<AreaEdit>) -> Element {
    let translator = use_translator();
    let mut open = use_signal(|| false);
    let hex = if mixed {
        translator.tr("editor-shape-color-mixed")
    } else {
        tint.ambient.color.to_hex()
    };
    let (class, style) = if mixed {
        ("style-swatch style-swatch--mixed", String::new())
    } else {
        ("style-swatch", format!("background-color: {hex}"))
    };
    let label = translator.tr_with(
        "area-bar-color-of",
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
                    label: translator.tr("area-bar-color"),
                    color: tint.ambient.color,
                    on_pick: move |color: Color| on_change.call(AreaEdit::Color(color)),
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
    use crate::i18n::Translator;
    use crate::routes::library::fixtures::dom_events::{Listeners, mount, mouse, type_text};

    #[derive(Clone, Default)]
    struct TintLog(Rc<RefCell<Vec<AreaEdit>>>);

    impl PartialEq for TintLog {
        fn eq(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.0, &other.0)
        }
    }

    #[component]
    fn Logged(log: TintLog, tint: AreaTint) -> Element {
        let sink = log.0.clone();
        rsx! {
            AreaBar { title: "Próxima área", tint, on_change: move |next| sink.borrow_mut().push(next) }
        }
    }

    fn bar(tint: AreaTint) -> (VirtualDom, Listeners, TintLog) {
        let log = TintLog::default();
        let props = LoggedProps {
            log: log.clone(),
            tint,
        };
        let mut dom = VirtualDom::new_with_props(Logged, props);
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        let listeners = mount(&mut dom);
        (dom, listeners, log)
    }

    #[test]
    fn ambient_shows_darkness_and_color() {
        let (dom, _, _) = bar(AreaTint::default());
        let html = dioxus_ssr::render(&dom);
        for present in [
            "Próxima área",
            "Ambiente",
            "Escuridão mágica",
            r#"aria-label="Escuridão: valor" value="0""#,
            "Cor da área: #ffffff",
        ] {
            assert!(html.contains(present), "{present}: {html}");
        }
    }

    #[test]
    fn magic_darkness_hides_them() {
        let tint = AreaTint {
            kind: AreaEffectKind::MagicDarkness,
            ..AreaTint::default()
        };
        let (dom, _, _) = bar(tint);
        let html = dioxus_ssr::render(&dom);
        for absent in ["Cor da área", "type=\"range\""] {
            assert!(!html.contains(absent), "{absent}: {html}");
        }
    }

    #[test]
    fn picking_an_effect_reports_it_once_and_the_marked_one_reports_nothing() {
        let (dom, listeners, log) = bar(AreaTint::default());
        mouse(&dom, "click", listeners.with_attr("aria-label", "Ambiente"));
        assert!(log.0.borrow().is_empty());
        mouse(
            &dom,
            "click",
            listeners.with_attr("aria-label", "Escuridão mágica"),
        );
        let sent = log.0.borrow().clone();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0], AreaEdit::Kind(AreaEffectKind::MagicDarkness));
    }

    #[test]
    fn a_light_area_has_the_controls_of_a_light_and_no_darkness() {
        let tint = AreaTint {
            kind: AreaEffectKind::Light,
            ..AreaTint::default()
        };
        let (dom, _, _) = bar(tint);
        let html = dioxus_ssr::render(&dom);
        for present in [
            r#"aria-label="Raio: valor" value="4""#,
            r#"aria-label="Intensidade: valor" value="90""#,
            r#"aria-label="Suavidade: valor" value="50""#,
            "Cor da luz: #ffd9a0",
        ] {
            assert!(html.contains(present), "{present}: {html}");
        }
        assert!(!html.contains("Escuridão: valor"), "{html}");
    }

    #[component]
    fn BothKinds() -> Element {
        let mixed = AreaMix {
            kind: true,
            ..AreaMix::default()
        };
        rsx! {
            AreaBar {
                title: "2 áreas selecionadas",
                tint: AreaTint::default(),
                mixed,
                on_change: |_| {},
            }
        }
    }

    #[test]
    fn both_effects_together_mark_none_and_hide_the_values() {
        let mut dom = VirtualDom::new(BothKinds);
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        for absent in ["aria-checked=\"true\"", "type=\"range\"", "Cor da área"] {
            assert!(!html.contains(absent), "{absent}: {html}");
        }
    }

    #[test]
    fn dragging_the_darkness_shows_the_number_and_reports_nothing_yet() {
        let (mut dom, listeners, log) = bar(AreaTint::default());
        let darkness = listeners.with_attr("aria-label", "Escuridão");
        type_text(&dom, darkness, "35");
        dom.render_immediate_to_vec();
        assert!(log.0.borrow().is_empty());
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains(r#"aria-label="Escuridão: valor" value="35""#),
            "{html}"
        );
    }
}
