//! `#moldura`: a moldura do editor ao abrir, com os componentes reais e o
//! Selecionar ativo; o viewport é o retângulo do `apoio`.

use daidalos_app::editor::frame::{SidePanels, TitleBar, ToolBar};
use daidalos_app::editor::tool::EditorTool;
use dioxus::prelude::*;

use crate::apoio::MapaEmBranco;

pub fn Tela() -> Element {
    rsx! {
        div { class: "editor-frame",
            TitleBar {}
            ToolBar {
                active: EditorTool::Select,
                show_tip: false,
                on_select: |_| {},
            }
            MapaEmBranco {}
            SidePanels {}
            footer { class: "status-bar" }
        }
    }
}
