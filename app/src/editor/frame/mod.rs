//! A moldura do editor (design system, "Moldura do editor"): barra de título,
//! barra de ferramentas, painéis da direita e rodapé. A grade que junta as
//! partes com o viewport mora na tela (`routes::editor`).

mod layers_panel;
mod shape_style_panel;
mod side_panels;
mod status_bar;
mod title_bar;
mod tool_bar;

pub use layers_panel::{
    LayerRow, LayersPanel, LayersPanelEvent, LayersPanelProps, drop_index, next_layer_name,
};
pub use shape_style_panel::{
    MAP_PALETTE, MixedStyle, SelectedShapes, ShapeStyle, ShapeStylePanel, ShapeStylePanelProps,
    StyleEdit,
};
pub use side_panels::{SidePanels, SidePanelsProps};
pub use status_bar::{StatusBar, StatusBarProps};
pub use title_bar::{TitleBar, TitleBarAccount, TitleBarHistory, TitleCrumb};
pub use tool_bar::{ToolBar, ToolBarProps};
