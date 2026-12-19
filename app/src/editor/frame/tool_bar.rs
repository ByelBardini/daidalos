//! Barra de ferramentas vertical da moldura: um botão por ferramenta, separador
//! entre os grupos e o tooltip com nome e atalho.

use dioxus::prelude::*;

use crate::components::{IconButton, IconButtonSize};
use crate::editor::tool::EditorTool;
use crate::i18n::{MessageArg, Translator, use_translator};

/// Barra das ferramentas. Só `active` sai com `aria-pressed="true"`;
/// `show_tip` deixa o tooltip da ativa aberto (escolhida pelo atalho);
/// `unavailable` lista as ferramentas desabilitadas (sem camada onde agir ou
/// camada de outro tipo).
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::ToolBar;
/// use daidalos_app::editor::tool::EditorTool;
/// use daidalos_app::i18n::Translator;
/// use dioxus::prelude::*;
///
/// fn rectangle_active() -> Element {
///     rsx! { ToolBar { active: EditorTool::Rectangle, show_tip: true, on_select: |_| {} } }
/// }
/// # let mut dom = VirtualDom::new(rectangle_active);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("aria-label=\"Retângulo (R)\""));
/// ```
#[component]
pub fn ToolBar(
    active: EditorTool,
    show_tip: bool,
    #[props(default)] unavailable: Vec<EditorTool>,
    on_select: EventHandler<EditorTool>,
) -> Element {
    let translator = use_translator();
    rsx! {
        div {
            class: "tool-bar",
            role: "toolbar",
            aria_label: translator.tr("editor-tools"),
            aria_orientation: "vertical",
            for tool in EditorTool::ALL {
                Fragment { key: "{tool:?}",
                    if tool.starts_group() {
                        div { class: "tool-bar__separator", role: "separator" }
                    }
                    ToolButton {
                        tool,
                        pressed: tool == active,
                        tip_shown: show_tip && tool == active,
                        disabled: unavailable.contains(&tool),
                        on_select,
                    }
                }
            }
        }
    }
}

/// Um botão da barra com o tooltip ao lado (escondido do leitor de tela: o
/// `aria-label` já diz nome e atalho).
#[component]
fn ToolButton(
    tool: EditorTool,
    pressed: bool,
    tip_shown: bool,
    disabled: bool,
    on_select: EventHandler<EditorTool>,
) -> Element {
    let translator = use_translator();
    let tip_class = if tip_shown {
        "tool-tip tool-tip--shown"
    } else {
        "tool-tip"
    };
    rsx! {
        div { class: "tool-bar__item",
            IconButton {
                icon: tool.icon(),
                aria_label: tool_label(&translator, tool),
                pressed: Some(pressed),
                disabled,
                size: IconButtonSize::Tool,
                onclick: move |_| on_select.call(tool),
            }
            span { class: tip_class, "aria-hidden": "true",
                {translator.tr(tool.name_key())}
                if let Some(shortcut) = tool.shortcut() {
                    kbd { "{shortcut}" }
                }
            }
        }
    }
}

/// "Retângulo (R)" com atalho, só o nome sem.
fn tool_label(translator: &Translator, tool: EditorTool) -> String {
    let name = translator.tr(tool.name_key());
    let Some(shortcut) = tool.shortcut() else {
        return name;
    };
    let args = [
        ("name", MessageArg::from(name)),
        ("shortcut", MessageArg::from(shortcut.to_string())),
    ];
    translator.tr_with("editor-tool-with-shortcut", &args)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O `EventHandler` só nasce dentro do runtime do Dioxus: a raiz do teste o cria.
    #[component]
    fn BarWithoutAction(
        active: EditorTool,
        show_tip: bool,
        unavailable: Vec<EditorTool>,
    ) -> Element {
        rsx! { ToolBar { active, show_tip, unavailable, on_select: |_| {} } }
    }

    fn render_bar(active: EditorTool, show_tip: bool) -> String {
        render_props(BarWithoutActionProps {
            active,
            show_tip,
            unavailable: Vec::new(),
        })
    }

    fn render_props(props: BarWithoutActionProps) -> String {
        let mut dom = VirtualDom::new_with_props(BarWithoutAction, props);
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// O trecho da tag `<button …>` com o `aria-label` dado.
    fn button_tag<'a>(html: &'a str, label: &str) -> &'a str {
        let at = html
            .find(&format!("aria-label=\"{label}\""))
            .expect("the bar has a button with that label");
        let start = html[..at]
            .rfind("<button")
            .expect("the label sits in a button");
        let end = at + html[at..].find('>').expect("the tag closes");
        &html[start..end]
    }

    #[test]
    fn only_the_active_tool_is_pressed() {
        let html = render_bar(EditorTool::Ellipse, false);
        assert_eq!(html.matches("aria-pressed=\"true\"").count(), 1, "{html}");
        assert!(
            html.contains("aria-label=\"Elipse (L)\" aria-pressed=\"true\""),
            "{html}"
        );
    }

    #[test]
    fn renders_fifteen_tool_buttons_in_order_in_a_vertical_toolbar() {
        let html = render_bar(EditorTool::Select, false);
        assert_eq!(html.matches("<button").count(), 15, "{html}");
        assert!(html.contains("role=\"toolbar\""), "{html}");
        assert!(html.contains("aria-label=\"Ferramentas\""), "{html}");
        let labels = [
            "Selecionar (V)",
            "Mão (H)",
            "Pincel (B)",
            "Célula (C)",
            "Borracha (E)",
            "Retângulo (R)",
            "Elipse (L)",
            "Polígono (P)",
            "Parede (W)",
            "Porta/Janela (D)",
            "Objeto (O)",
            "Dispersão (S)",
            "Luz (I)",
            "Área de luz (A)",
            "Nota (N)",
        ];
        let at: Vec<usize> = labels
            .iter()
            .map(|label| html.find(label).expect("every tool has its button"))
            .collect();
        assert!(at.is_sorted(), "{html}");
    }

    #[test]
    fn six_separators_split_the_tool_groups() {
        let html = render_bar(EditorTool::Select, false);
        let order: Vec<&str> = html
            .split("<div class=\"tool-bar__")
            .skip(1)
            .map(|piece| piece.split('"').next().unwrap_or_default())
            .collect();
        let expected = [
            "item",
            "item",
            "separator",
            "item",
            "item",
            "item",
            "separator",
            "item",
            "item",
            "item",
            "separator",
            "item",
            "item",
            "separator",
            "item",
            "item",
            "separator",
            "item",
            "item",
            "separator",
            "item",
        ];
        assert_eq!(order, expected, "{html}");
    }

    #[test]
    fn disabled_shapes_leave_select_and_hand_enabled() {
        let html = render_props(BarWithoutActionProps {
            active: EditorTool::Select,
            show_tip: false,
            unavailable: vec![
                EditorTool::Rectangle,
                EditorTool::Ellipse,
                EditorTool::Polygon,
            ],
        });
        for label in ["Retângulo (R)", "Elipse (L)", "Polígono (P)"] {
            assert!(
                button_tag(&html, label).contains(" disabled"),
                "{label}: {html}"
            );
        }
        for label in [
            "Selecionar (V)",
            "Mão (H)",
            "Parede (W)",
            "Porta/Janela (D)",
        ] {
            assert!(
                !button_tag(&html, label).contains("disabled"),
                "{label}: {html}"
            );
        }
    }

    #[test]
    fn disabled_wall_tools_leave_the_shapes_enabled() {
        let html = render_props(BarWithoutActionProps {
            active: EditorTool::Select,
            show_tip: false,
            unavailable: vec![EditorTool::Wall, EditorTool::OpeningTool],
        });
        for label in ["Parede (W)", "Porta/Janela (D)"] {
            assert!(
                button_tag(&html, label).contains(" disabled"),
                "{label}: {html}"
            );
        }
        assert!(
            !button_tag(&html, "Retângulo (R)").contains("disabled"),
            "{html}"
        );
    }

    #[test]
    fn tools_are_enabled_by_default() {
        let html = render_bar(EditorTool::Select, false);
        assert!(!html.contains("disabled"), "{html}");
    }

    #[test]
    fn shortcut_choice_opens_the_tip_of_the_active_tool() {
        let html = render_bar(EditorTool::Polygon, true);
        assert_eq!(html.matches("tool-tip--shown").count(), 1, "{html}");
        assert!(
            html.contains("tool-tip tool-tip--shown\" aria-hidden=\"true\">Polígono<kbd>P</kbd>"),
            "{html}"
        );
    }

    #[test]
    fn click_choice_keeps_every_tip_closed() {
        let html = render_bar(EditorTool::Polygon, false);
        assert!(!html.contains("tool-tip--shown"), "{html}");
    }
}
