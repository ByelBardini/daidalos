//! Caixa de seleção sem preenchimento: a caixa vazia de borda `input`; marcada,
//! borda e ✓ em `primary`. O `input` real continua lá (escondido só da vista),
//! então teclado e leitor de tela funcionam como numa caixa nativa.

use dioxus::prelude::*;

/// O ✓ da caixa marcada (Lucide `check`, ver `app/assets/CREDITS.md`).
const CHECK_MARK_PATH: &str = "M20 6 9 17l-5-5";

/// Caixa de seleção com o rótulo à direita (`label.checkbox-field`).
/// `onchange` recebe o novo estado; `disabled` trava a caixa (a 21ª tag).
///
/// # Examples
///
/// ```
/// use daidalos_app::components::CheckboxField;
/// use dioxus::prelude::*;
///
/// fn keep_signed_in() -> Element {
///     rsx! { CheckboxField { checked: true, label: "Manter conectado", onchange: |_| {} } }
/// }
/// # let mut dom = VirtualDom::new(keep_signed_in);
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("data-checked=\"true\""));
/// ```
#[component]
pub fn CheckboxField(
    checked: bool,
    #[props(into)] label: String,
    #[props(default)] disabled: bool,
    onchange: EventHandler<bool>,
) -> Element {
    rsx! {
        label { class: "checkbox-field",
            input {
                class: "checkbox-field__input",
                r#type: "checkbox",
                checked,
                disabled,
                onchange: move |event: FormEvent| onchange.call(event.checked()),
            }
            span { class: "checkbox-box", "data-checked": "{checked}",
                if checked {
                    svg {
                        class: "checkbox-box__mark",
                        view_box: "0 0 24 24",
                        fill: "none",
                        stroke: "currentColor",
                        stroke_width: "3",
                        stroke_linecap: "round",
                        stroke_linejoin: "round",
                        "aria-hidden": "true",
                        "focusable": "false",
                        path { d: CHECK_MARK_PATH }
                    }
                }
            }
            "{label}"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn checked_box() -> Element {
        rsx! { CheckboxField { checked: true, label: "Manter conectado", onchange: |_| {} } }
    }

    fn unchecked_box() -> Element {
        rsx! { CheckboxField { checked: false, label: "Manter conectado", onchange: |_| {} } }
    }

    #[test]
    fn checked_box_is_checked_and_shows_the_mark() {
        let html = render(checked_box);
        assert!(html.contains("type=\"checkbox\""), "{html}");
        assert!(html.contains(" checked"), "{html}");
        assert!(html.contains("data-checked=\"true\""), "{html}");
        assert!(html.contains("checkbox-box__mark"), "{html}");
        assert!(html.contains("Manter conectado"), "{html}");
    }

    #[test]
    fn unchecked_box_is_empty() {
        let html = render(unchecked_box);
        assert!(!html.contains(" checked"), "{html}");
        assert!(html.contains("data-checked=\"false\""), "{html}");
        assert!(!html.contains("checkbox-box__mark"), "{html}");
    }

    fn locked_box() -> Element {
        rsx! { CheckboxField { checked: false, disabled: true, label: "sessão 15", onchange: |_| {} } }
    }

    #[test]
    fn a_locked_box_is_disabled_and_a_free_one_is_not() {
        assert!(render(locked_box).contains(" disabled"), "locked");
        assert!(!render(unchecked_box).contains("disabled"), "free");
    }

    #[test]
    fn real_input_stays_inside_the_label_and_focusable() {
        let html = render(checked_box);
        assert!(
            html.starts_with("<label class=\"checkbox-field\""),
            "{html}"
        );
        assert!(html.contains("class=\"checkbox-field__input\""), "{html}");
        assert!(!html.contains("tabindex"), "{html}");
    }
}
