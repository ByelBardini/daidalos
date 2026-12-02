//! Barra de ferramentas vertical da moldura: um botão por ferramenta, separador
//! entre os grupos e o tooltip com nome e atalho.

use dioxus::prelude::*;

use crate::components::{IconButton, IconButtonSize};
use crate::editor::tool::EditorTool;
use crate::i18n::{MessageArg, Translator, use_translator};

/// Barra das 10 ferramentas. Só `active` sai com `aria-pressed="true"`;
/// `show_tip` deixa o tooltip da ativa aberto (escolhida pelo atalho).
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::ToolBar;
/// use daidalos_app::editor::tool::EditorTool;
/// use daidalos_app::i18n::Translator;
/// use dioxus::prelude::*;
///
/// fn wall_active() -> Element {
///     rsx! { ToolBar { active: EditorTool::Wall, show_tip: true, on_select: |_| {} } }
/// }
/// # let mut dom = VirtualDom::new(wall_active);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("aria-label=\"Parede (W)\""));
/// ```
#[component]
pub fn ToolBar(active: EditorTool, show_tip: bool, on_select: EventHandler<EditorTool>) -> Element {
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

/// "Parede (W)" com atalho, só "Pintar célula" sem.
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
    fn BarWithoutAction(active: EditorTool, show_tip: bool) -> Element {
        rsx! { ToolBar { active, show_tip, on_select: |_| {} } }
    }

    fn render_bar(active: EditorTool, show_tip: bool) -> String {
        let props = BarWithoutActionProps { active, show_tip };
        let mut dom = VirtualDom::new_with_props(BarWithoutAction, props);
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn only_the_active_tool_is_pressed() {
        let html = render_bar(EditorTool::Wall, false);
        assert_eq!(html.matches("aria-pressed=\"true\"").count(), 1, "{html}");
        assert!(
            html.contains("aria-label=\"Parede (W)\" aria-pressed=\"true\""),
            "{html}"
        );
    }

    #[test]
    fn renders_ten_tool_buttons_in_a_vertical_toolbar() {
        let html = render_bar(EditorTool::Select, false);
        assert_eq!(html.matches("<button").count(), 10, "{html}");
        assert!(html.contains("role=\"toolbar\""), "{html}");
        assert!(html.contains("aria-label=\"Ferramentas\""), "{html}");
    }

    #[test]
    fn separators_split_paint_walls_and_objects() {
        let html = render_bar(EditorTool::Select, false);
        let order: Vec<&str> = html
            .split("<div class=\"tool-bar__")
            .skip(1)
            .map(|piece| piece.split('"').next().unwrap_or_default())
            .collect();
        let expected = [
            "item",
            "item",
            "item",
            "item",
            "item",
            "separator",
            "item",
            "item",
            "separator",
            "item",
            "item",
            "item",
        ];
        assert_eq!(order, expected, "{html}");
    }

    #[test]
    fn tool_without_shortcut_is_labelled_by_name_only() {
        let html = render_bar(EditorTool::Select, false);
        assert!(html.contains("aria-label=\"Pintar célula\""), "{html}");
        assert!(html.contains("aria-label=\"Selecionar (V)\""), "{html}");
    }

    #[test]
    fn shortcut_choice_opens_the_tip_of_the_active_tool() {
        let html = render_bar(EditorTool::Wall, true);
        assert_eq!(html.matches("tool-tip--shown").count(), 1, "{html}");
        assert!(
            html.contains("tool-tip tool-tip--shown\" aria-hidden=\"true\">Parede<kbd>W</kbd>"),
            "{html}"
        );
    }

    #[test]
    fn click_choice_keeps_every_tip_closed() {
        let html = render_bar(EditorTool::Wall, false);
        assert!(!html.contains("tool-tip--shown"), "{html}");
    }
}
