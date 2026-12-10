//! O número ao lado de um controle das barras: também se digita. Enter ou Tab
//! confirmam; Esc ou clicar fora desistem (o clique no mapa troca a seleção
//! antes do `blur`, e o valor cairia na luz errada).

use dioxus::prelude::*;

use super::bar_slider::Track;
use crate::i18n::{MessageArg, use_translator};

/// O número digitado, preso em `min..=max`; texto que não é número, nenhum.
/// Aceita vírgula ou ponto e o "%" no fim.
fn typed_number(text: &str, min: f32, max: f32) -> Option<f32> {
    let plain = text
        .trim()
        .trim_end_matches('%')
        .trim_end()
        .replace(',', ".");
    let value: f32 = plain.parse().ok()?;
    value.is_finite().then(|| value.clamp(min, max))
}

/// O campo do controle `track`. `shown` é o número formatado; vazio ("—" no
/// lugar) quando as escolhidas diferem. `unit` vem depois do campo.
#[component]
pub(super) fn BarNumber(
    track: Track,
    shown: String,
    #[props(default)] unit: Option<String>,
    on_commit: EventHandler<f32>,
) -> Element {
    let translator = use_translator();
    let mut draft = use_signal(|| None::<String>);
    let (min, max) = (track.min, track.max);
    let mut commit = move || {
        let typed = draft.write().take();
        if let Some(value) = typed.and_then(|text| typed_number(&text, min, max)) {
            on_commit.call(value);
        }
    };
    let name = [("name", MessageArg::from(track.label.as_str()))];
    rsx! {
        span { class: "object-bar__value bar-number",
            input {
                class: "bar-number__field",
                r#type: "text",
                inputmode: "decimal",
                spellcheck: "false",
                aria_label: translator.tr_with("bar-number-of", &name),
                value: draft().unwrap_or(shown),
                placeholder: "—",
                oninput: move |event: FormEvent| draft.set(Some(event.value())),
                onkeydown: move |event: KeyboardEvent| {
                    // As teclas são do campo: Delete e as letras não chegam ao editor.
                    event.stop_propagation();
                    match event.key() {
                        Key::Enter | Key::Tab => commit(),
                        Key::Escape => draft.set(None),
                        _ => {}
                    }
                },
                onblur: move |_| draft.set(None),
            }
            if let Some(unit) = unit {
                span { "{unit}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;
    use crate::components::key_events::press_key;
    use crate::i18n::Translator;
    use crate::routes::library::fixtures::dom_events::{Listeners, mount, type_text};

    #[derive(Clone, Default)]
    struct Log(Rc<RefCell<Vec<f32>>>);

    impl PartialEq for Log {
        fn eq(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.0, &other.0)
        }
    }

    #[component]
    fn Logged(log: Log) -> Element {
        let sink = log.0.clone();
        let track = Track {
            label: "Raio".to_owned(),
            min: 0.5,
            max: 40.0,
            step: 0.5,
            value: 4.0,
        };
        rsx! {
            BarNumber {
                track,
                shown: "4",
                on_commit: move |value| sink.borrow_mut().push(value),
            }
        }
    }

    fn field() -> (VirtualDom, Listeners, Log) {
        let log = Log::default();
        let mut dom = VirtualDom::new_with_props(Logged, LoggedProps { log: log.clone() });
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        let listeners = mount(&mut dom);
        (dom, listeners, log)
    }

    /// Digita `text` e aperta `key`; devolve o que o campo mostra depois.
    fn typed(text: &str, key: Key) -> (String, Vec<f32>) {
        let (mut dom, listeners, log) = field();
        let input = listeners.with_attr("aria-label", "Raio: valor");
        type_text(&dom, input, text);
        dom.render_immediate_to_vec();
        press_key(&dom, input, key);
        dom.render_immediate_to_vec();
        let sent = log.0.borrow().clone();
        (dioxus_ssr::render(&dom), sent)
    }

    #[test]
    fn a_comma_a_dot_or_a_percent_sign_is_a_number_inside_the_range() {
        assert_eq!(typed_number(" 12,5 ", 0.5, 40.0), Some(12.5));
        assert_eq!(typed_number("12.5", 0.5, 40.0), Some(12.5));
        assert_eq!(typed_number("60 %", 0.0, 100.0), Some(60.0));
        assert_eq!(typed_number("900", 0.5, 40.0), Some(40.0));
        assert_eq!(typed_number("0", 0.5, 40.0), Some(0.5));
    }

    #[test]
    fn text_that_is_not_a_number_is_no_choice() {
        for text in ["", "  ", "abc", "NaN", "inf", "1,2,3"] {
            assert_eq!(typed_number(text, 0.5, 40.0), None, "{text}");
        }
    }

    #[test]
    fn enter_and_tab_send_the_number_once() {
        for key in [Key::Enter, Key::Tab] {
            let (html, sent) = typed("27,5", key);
            assert_eq!(sent, [27.5]);
            assert!(html.contains("value=\"4\""), "{html}");
        }
    }

    #[test]
    fn escape_or_garbage_goes_back_to_the_current_number() {
        for (text, key) in [("27", Key::Escape), ("abc", Key::Enter)] {
            let (html, sent) = typed(text, key);
            assert!(sent.is_empty(), "{sent:?}");
            assert!(html.contains("value=\"4\""), "{html}");
        }
    }
}
