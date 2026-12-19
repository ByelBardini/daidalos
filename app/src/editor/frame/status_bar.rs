//! Rodapé da moldura: a célula sob o cursor, os botões de zoom e
//! enquadramento, o interruptor do snap, o controle do grid e, na cena de
//! carga, o fps à esquerda; a dica da ferramenta ativa à direita.

use daidalos_core::geometry::CellCoord;
use dioxus::prelude::*;

use crate::components::{IconButton, IconName};
use crate::editor::fps_meter::FrameRateReadout;
use crate::editor::navigation_keys::NavigationAction;
use crate::editor::tool::EditorTool;
use crate::i18n::{Translator, use_translator};

/// Rodapé com a célula sob o cursor (`cursor`, vazio com o cursor fora do
/// viewport); os botões Afastar, o zoom em porcentagem, Aproximar,
/// Enquadrar tudo e Ir para a origem, que pedem a [`NavigationAction`] a
/// `on_navigate`; o interruptor do snap (`snap_on`, que `on_toggle_snap`
/// troca); o `grid_control` (o [`GridControl`](super::GridControl) de quem
/// monta), logo depois do snap; e a dica de `tool` ("Arraste para mover a vista" para a Mão). Com
/// `frame_rate` diferente de [`FrameRateReadout::Off`] (a cena de carga),
/// mostra o fps ("58 fps · 17,2 ms") depois do snap e troca a dica pela da
/// cena de carga. Com `hint` (a camada ativa recusa desenho), esse texto
/// toma o lugar da dica da ferramenta. Com `minimap` (se o minimapa está à
/// vista), mostra o botão "minimapa", que chama `on_toggle_minimap`.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::StatusBar;
/// use daidalos_app::editor::tool::EditorTool;
/// use daidalos_app::i18n::Translator;
/// use daidalos_core::geometry::CellCoord;
/// use dioxus::prelude::*;
///
/// fn footer() -> Element {
///     rsx! { StatusBar { tool: EditorTool::Select, cursor: CellCoord::new(3, -1), zoom_percent: 100.0 } }
/// }
/// # let mut dom = VirtualDom::new(footer);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # let html = dioxus_ssr::render(&dom);
/// # assert!(html.contains("x 3 · y −1"), "{html}");
/// # assert!(html.contains("Snap ligado"), "{html}");
/// ```
#[component]
pub fn StatusBar(
    tool: EditorTool,
    cursor: Option<CellCoord>,
    #[props(default = 100.0)] zoom_percent: f32,
    #[props(default)] frame_rate: FrameRateReadout,
    #[props(default = true)] snap_on: bool,
    #[props(default)] on_navigate: Option<EventHandler<NavigationAction>>,
    #[props(default)] on_toggle_snap: Option<EventHandler<()>>,
    #[props(default)] grid_control: Option<Element>,
    #[props(default)] hint: Option<String>,
    #[props(default)] warn: bool,
    #[props(default)] minimap: Option<bool>,
    #[props(default)] on_toggle_minimap: Option<EventHandler<()>>,
) -> Element {
    let translator = use_translator();
    let cell = cursor.map(|cell| cell_text(&translator, cell));
    let fps = frame_rate_text(&translator, frame_rate);
    let hint_key = match frame_rate {
        FrameRateReadout::Off => tool.hint_key(),
        _ => "editor-stress-scene-hint",
    };
    let hint = hint.unwrap_or_else(|| translator.tr(hint_key));
    rsx! {
        footer { class: "status-bar",
            span { class: "status-bar__cell", {cell} }
            ZoomControls { zoom_percent, on_navigate }
            SnapSwitch { snap_on, on_toggle_snap }
            {grid_control}
            if let Some(fps) = fps {
                span { class: "status-bar__fps", {fps} }
            }
            if let Some(shown) = minimap {
                MinimapToggle { shown, on_toggle_minimap }
            }
            span {
                class: if warn { "status-bar__hint status-bar__hint--warn" } else { "status-bar__hint" },
                {hint}
            }
        }
    }
}

/// −, o zoom, +, Enquadrar tudo e Ir para a origem.
#[component]
fn ZoomControls(zoom_percent: f32, on_navigate: Option<EventHandler<NavigationAction>>) -> Element {
    let translator = use_translator();
    let button = |icon: IconName, label_key: &str, action: NavigationAction| {
        rsx! {
            IconButton {
                icon,
                aria_label: translator.tr(label_key),
                onclick: move |_| {
                    if let Some(navigate) = on_navigate {
                        navigate.call(action);
                    }
                },
            }
        }
    };
    rsx! {
        span { class: "status-bar__zoom",
            {button(IconName::Minus, "editor-zoom-out", NavigationAction::ZoomOut)}
            span { class: "status-bar__zoom-value", {zoom_text(&translator, zoom_percent)} }
            {button(IconName::Plus, "editor-zoom-in", NavigationAction::ZoomIn)}
            {button(IconName::Fit, "editor-fit-all", NavigationAction::FitAll)}
            {button(IconName::Origin, "editor-go-to-origin", NavigationAction::GoToOrigin)}
        }
    }
}

/// O interruptor do snap: botão com `aria-pressed`, o indicador e "snap".
#[component]
fn SnapSwitch(snap_on: bool, on_toggle_snap: Option<EventHandler<()>>) -> Element {
    let translator = use_translator();
    let label_key = if snap_on {
        "editor-snap-on"
    } else {
        "editor-snap-off"
    };
    rsx! {
        button {
            class: "status-bar__snap",
            r#type: "button",
            aria_pressed: snap_on.to_string(),
            aria_label: translator.tr(label_key),
            onclick: move |_| {
                if let Some(toggle) = on_toggle_snap {
                    toggle.call(());
                }
            },
            span { class: "switch-indicator", aria_hidden: "true", "data-on": snap_on.to_string() }
            {translator.tr("editor-snap")}
        }
    }
}

/// "minimapa", com `aria-pressed` enquanto ele está à vista.
#[component]
fn MinimapToggle(shown: bool, on_toggle_minimap: Option<EventHandler<()>>) -> Element {
    let translator = use_translator();
    rsx! {
        button {
            class: "status-bar__minimap",
            r#type: "button",
            aria_pressed: shown.to_string(),
            title: translator.tr("editor-minimap-tip"),
            onclick: move |_| {
                if let Some(toggle) = on_toggle_minimap {
                    toggle.call(());
                }
            },
            {translator.tr("editor-minimap")}
        }
    }
}

/// "58 fps · 17,2 ms" pela mediana; "— fps" antes do primeiro quadro.
fn frame_rate_text(translator: &Translator, readout: FrameRateReadout) -> Option<String> {
    match readout {
        FrameRateReadout::Off => None,
        FrameRateReadout::Waiting => Some(translator.tr("editor-frame-rate-waiting")),
        FrameRateReadout::Measured(stats) => Some(translator.tr_with(
            "editor-frame-rate",
            &[
                ("fps", stats.fps().round().into()),
                ("frame-ms", stats.median_ms().into()),
            ],
        )),
    }
}

/// "x −4 · y 7".
fn cell_text(translator: &Translator, cell: CellCoord) -> String {
    translator.tr_with(
        "editor-cursor-cell",
        &[("x", cell.x().into()), ("y", cell.y().into())],
    )
}

/// "140 %": o zoom em porcentagem inteira.
fn zoom_text(translator: &Translator, percent: f32) -> String {
    translator.tr_with("editor-zoom-percent", &[("value", percent.round().into())])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::fps_meter::FrameMeter;
    use crate::i18n::Translator;

    fn render_footer(tool: EditorTool) -> String {
        render_footer_at(tool, None, 100.0)
    }

    fn render_footer_at(tool: EditorTool, cursor: Option<CellCoord>, zoom_percent: f32) -> String {
        render_props(StatusBarProps {
            tool,
            cursor,
            zoom_percent,
            frame_rate: FrameRateReadout::Off,
            snap_on: true,
            on_navigate: None,
            on_toggle_snap: None,
            grid_control: None,
            hint: None,
            warn: false,
            minimap: None,
            on_toggle_minimap: None,
        })
    }

    fn render_with_rate(frame_rate: FrameRateReadout) -> String {
        render_props(StatusBarProps {
            tool: EditorTool::Select,
            cursor: Some(CellCoord::new(41, 28)),
            zoom_percent: 25.0,
            frame_rate,
            snap_on: true,
            on_navigate: None,
            on_toggle_snap: None,
            grid_control: None,
            hint: None,
            warn: false,
            minimap: None,
            on_toggle_minimap: None,
        })
    }

    fn render_props(props: StatusBarProps) -> String {
        let mut dom = VirtualDom::new_with_props(StatusBar, props);
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn shows_the_hint_of_the_hand_tool() {
        let html = render_footer(EditorTool::Hand);
        assert!(
            html.contains("<span class=\"status-bar__hint\">Arraste para mover a vista</span>"),
            "{html}"
        );
    }

    #[test]
    fn hint_follows_the_active_tool() {
        let html = render_footer(EditorTool::Select);
        assert!(
            html.contains("Clique numa forma para selecionar · arraste para selecionar em caixa"),
            "{html}"
        );
        assert!(!html.contains("mover a vista"), "{html}");
    }

    #[test]
    fn blocked_layer_text_replaces_the_tool_hint() {
        let html = render_props(StatusBarProps {
            tool: EditorTool::Rectangle,
            cursor: None,
            zoom_percent: 100.0,
            frame_rate: FrameRateReadout::Off,
            snap_on: true,
            on_navigate: None,
            on_toggle_snap: None,
            grid_control: None,
            hint: Some("Crie uma camada para desenhar.".to_owned()),
            warn: false,
            minimap: None,
            on_toggle_minimap: None,
        });
        assert!(
            html.contains("<span class=\"status-bar__hint\">Crie uma camada para desenhar.</span>"),
            "{html}"
        );
        assert!(!html.contains("traçar o retângulo"), "{html}");
    }

    #[test]
    fn shows_the_cell_under_the_cursor_and_the_zoom() {
        let html = render_footer_at(EditorTool::Select, Some(CellCoord::new(-4, 7)), 140.0);
        assert!(
            html.contains("<span class=\"status-bar__cell\">x −4 · y 7</span>"),
            "{html}"
        );
        assert!(
            html.contains("<span class=\"status-bar__zoom-value\">140 %</span>"),
            "{html}"
        );
    }

    #[test]
    fn zoom_is_shown_as_a_whole_percent() {
        let html = render_footer_at(EditorTool::Select, None, 142.857);
        assert!(
            html.contains("<span class=\"status-bar__zoom-value\">143 %</span>"),
            "{html}"
        );
    }

    #[test]
    fn cell_is_empty_with_the_cursor_outside() {
        let html = render_footer_at(EditorTool::Select, None, 100.0);
        assert!(
            html.contains("<span class=\"status-bar__cell\"></span>"),
            "{html}"
        );
        assert!(!html.contains("x "), "{html}");
    }

    #[test]
    fn cell_and_zoom_come_before_the_snap_state() {
        let html = render_footer_at(EditorTool::Select, Some(CellCoord::new(0, 0)), 100.0);
        let at = |text: &str| html.find(text).expect("the footer shows every part");
        assert!(at("x 0 · y 0") < at("status-bar__snap"), "{html}");
        assert!(at("100 %") < at("status-bar__snap"), "{html}");
    }

    fn measured_58_fps() -> FrameRateReadout {
        let mut meter = FrameMeter::default();
        for _ in 0..10 {
            meter.record(17.2).expect("17.2 ms is a duration");
        }
        meter.readout()
    }

    #[test]
    fn stress_scene_shows_the_median_fps_and_frame_time() {
        let html = render_with_rate(measured_58_fps());
        assert!(
            html.contains("<span class=\"status-bar__fps\">58 fps · 17,2 ms</span>"),
            "{html}"
        );
    }

    #[test]
    fn fps_comes_after_the_snap_state_and_before_the_hint() {
        let html = render_with_rate(measured_58_fps());
        let at = |text: &str| html.find(text).expect("the footer shows every part");
        assert!(at("status-bar__snap") < at("58 fps"), "{html}");
        assert!(at("58 fps") < at("status-bar__hint"), "{html}");
    }

    #[test]
    fn stress_scene_without_frames_shows_a_dash() {
        let html = render_with_rate(FrameRateReadout::Waiting);
        assert!(
            html.contains("<span class=\"status-bar__fps\">— fps</span>"),
            "{html}"
        );
    }

    #[test]
    fn stress_scene_swaps_the_tool_hint_for_the_measuring_hint() {
        let html = render_with_rate(FrameRateReadout::Waiting);
        assert!(
            html.contains("Cena de carga: arraste com o botão do meio e use a roda para medir"),
            "{html}"
        );
        assert!(!html.contains("Clique numa forma"), "{html}");
    }

    #[test]
    fn normal_scene_has_no_fps_text() {
        let html = render_footer(EditorTool::Select);
        assert!(!html.contains("fps"), "{html}");
        assert!(!html.contains("status-bar__fps"), "{html}");
    }

    fn render_snap(snap_on: bool) -> String {
        render_props(StatusBarProps {
            tool: EditorTool::Select,
            cursor: None,
            zoom_percent: 100.0,
            frame_rate: FrameRateReadout::Off,
            snap_on,
            on_navigate: None,
            on_toggle_snap: None,
            grid_control: None,
            hint: None,
            warn: false,
            minimap: None,
            on_toggle_minimap: None,
        })
    }

    #[test]
    fn snap_off_is_an_unpressed_switch() {
        let html = render_snap(false);
        assert!(html.contains("aria-pressed=\"false\""), "{html}");
        assert!(html.contains("aria-label=\"Snap desligado\""), "{html}");
        assert!(html.contains("data-on=\"false\""), "{html}");
    }

    #[test]
    fn snap_on_is_a_pressed_switch() {
        let html = render_snap(true);
        assert!(html.contains("aria-pressed=\"true\""), "{html}");
        assert!(html.contains("aria-label=\"Snap ligado\""), "{html}");
        assert!(html.contains(">snap</button>"), "{html}");
    }

    #[test]
    fn grid_control_is_drawn_right_after_the_snap_switch() {
        fn footer() -> Element {
            rsx! {
                StatusBar {
                    tool: EditorTool::Select,
                    cursor: None,
                    frame_rate: FrameRateReadout::Waiting,
                    grid_control: rsx! { span { "slot do grid" } },
                }
            }
        }
        let mut dom = VirtualDom::new(footer);
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let at = |text: &str| html.find(text).expect("the footer shows every part");
        assert!(at("status-bar__snap") < at("slot do grid"), "{html}");
        assert!(at("slot do grid") < at("status-bar__fps"), "{html}");
    }

    #[test]
    fn footer_has_the_four_navigation_buttons_in_order() {
        let html = render_footer(EditorTool::Select);
        let labels = [
            "Afastar (Ctrl+−)",
            "Aproximar (Ctrl+=)",
            "Enquadrar tudo (Shift+1)",
            "Ir para a origem (Shift+0)",
        ];
        let at = |label: &str| {
            html.find(&format!("aria-label=\"{label}\""))
                .expect("the footer has every navigation button")
        };
        assert!(at(labels[0]) < at(labels[1]), "{html}");
        assert!(at(labels[1]) < at(labels[2]), "{html}");
        assert!(at(labels[2]) < at(labels[3]), "{html}");
    }

    #[test]
    fn zoom_value_sits_between_minus_and_plus() {
        let html = render_footer(EditorTool::Select);
        let at = |text: &str| html.find(text).expect("the footer shows every part");
        assert!(at("Afastar") < at("status-bar__zoom-value"), "{html}");
        assert!(at("status-bar__zoom-value") < at("Aproximar"), "{html}");
    }

    fn render_minimap(minimap: Option<bool>) -> String {
        render_props(StatusBarProps {
            tool: EditorTool::Select,
            cursor: None,
            zoom_percent: 100.0,
            frame_rate: FrameRateReadout::Off,
            snap_on: true,
            on_navigate: None,
            on_toggle_snap: None,
            grid_control: None,
            hint: None,
            warn: false,
            minimap,
            on_toggle_minimap: None,
        })
    }

    #[test]
    fn minimap_button_is_pressed_while_the_minimap_shows() {
        let html = render_minimap(Some(true));
        let button = "class=\"status-bar__minimap\" type=\"button\" aria-pressed=\"true\"";
        assert!(html.contains(button), "{html}");
        assert!(html.contains("title=\"Minimapa (M)\""), "{html}");
        assert!(html.contains(">minimapa</button>"), "{html}");
    }

    #[test]
    fn minimap_button_is_unpressed_with_the_minimap_hidden() {
        let html = render_minimap(Some(false));
        let button = "class=\"status-bar__minimap\" type=\"button\" aria-pressed=\"false\"";
        assert!(html.contains(button), "{html}");
    }

    #[test]
    fn footer_without_minimap_has_no_button() {
        let html = render_minimap(None);
        assert!(!html.contains("minimap"), "{html}");
    }
}
