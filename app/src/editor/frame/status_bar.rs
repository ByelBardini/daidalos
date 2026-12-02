//! Rodapé da moldura: a célula sob o cursor, o zoom, o estado do snap e,
//! na cena de carga, o fps à esquerda; a dica da ferramenta ativa à direita.

use daidalos_core::geometry::CellCoord;
use dioxus::prelude::*;

use crate::editor::fps_meter::FrameRateReadout;
use crate::editor::tool::EditorTool;
use crate::i18n::{Translator, use_translator};

/// Rodapé com a célula sob o cursor (`cursor`, vazio com o cursor fora do
/// viewport), o zoom em porcentagem e a dica de `tool` ("Clique ponto a
/// ponto; duplo clique encerra a parede" para a Parede). Com `frame_rate`
/// diferente de [`FrameRateReadout::Off`] (a cena de carga), mostra o fps
/// ("58 fps · 17,2 ms") depois do snap e troca a dica pela da cena de carga.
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
/// # assert!(html.contains("snap ligado"), "{html}");
/// ```
#[component]
pub fn StatusBar(
    tool: EditorTool,
    cursor: Option<CellCoord>,
    #[props(default = 100.0)] zoom_percent: f32,
    #[props(default)] frame_rate: FrameRateReadout,
) -> Element {
    let translator = use_translator();
    let cell = cursor.map(|cell| cell_text(&translator, cell));
    let fps = frame_rate_text(&translator, frame_rate);
    let hint = match frame_rate {
        FrameRateReadout::Off => tool.hint_key(),
        _ => "editor-stress-scene-hint",
    };
    rsx! {
        footer { class: "status-bar",
            span { class: "status-bar__cell", {cell} }
            span { {zoom_text(&translator, zoom_percent)} }
            span { {translator.tr("editor-snap-on")} }
            if let Some(fps) = fps {
                span { class: "status-bar__fps", {fps} }
            }
            span { class: "status-bar__hint", {translator.tr(hint)} }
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
        })
    }

    fn render_with_rate(frame_rate: FrameRateReadout) -> String {
        render_props(StatusBarProps {
            tool: EditorTool::Select,
            cursor: Some(CellCoord::new(41, 28)),
            zoom_percent: 25.0,
            frame_rate,
        })
    }

    fn render_props(props: StatusBarProps) -> String {
        let mut dom = VirtualDom::new_with_props(StatusBar, props);
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn shows_the_hint_of_the_wall_tool() {
        let html = render_footer(EditorTool::Wall);
        assert!(
            html.contains(
                "<span class=\"status-bar__hint\">Clique ponto a ponto; duplo clique encerra a parede</span>"
            ),
            "{html}"
        );
    }

    #[test]
    fn hint_follows_the_active_tool() {
        let html = render_footer(EditorTool::Select);
        assert!(
            html.contains("Clique para selecionar; arraste para selecionar em caixa"),
            "{html}"
        );
        assert!(!html.contains("duplo clique"), "{html}");
    }

    #[test]
    fn shows_the_cell_under_the_cursor_and_the_zoom() {
        let html = render_footer_at(EditorTool::Select, Some(CellCoord::new(-4, 7)), 140.0);
        assert!(
            html.contains("<span class=\"status-bar__cell\">x −4 · y 7</span><span>140 %</span>"),
            "{html}"
        );
    }

    #[test]
    fn zoom_is_shown_as_a_whole_percent() {
        let html = render_footer_at(EditorTool::Select, None, 142.857);
        assert!(html.contains("<span>143 %</span>"), "{html}");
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
        assert!(at("x 0 · y 0") < at("snap ligado"), "{html}");
        assert!(at("100 %") < at("snap ligado"), "{html}");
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
        assert!(at("snap ligado") < at("58 fps"), "{html}");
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
        assert!(!html.contains("Clique para selecionar"), "{html}");
    }

    #[test]
    fn normal_scene_has_no_fps_text() {
        let html = render_footer(EditorTool::Select);
        assert!(!html.contains("fps"), "{html}");
        assert!(!html.contains("status-bar__fps"), "{html}");
    }
}
