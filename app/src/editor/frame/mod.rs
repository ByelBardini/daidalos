//! A moldura do editor (design system, "Moldura do editor"): barra de título,
//! barra de ferramentas, painéis da direita, barra de estilo sobre o
//! viewport e rodapé. A grade que junta as
//! partes com o viewport mora na tela (`routes::editor`).

mod color_popover;
mod hsv;
mod layers_panel;
mod shape_style;
mod side_panels;
mod status_bar;
mod style_bar;
mod texture_tab;
mod title_bar;
mod tool_bar;

pub use color_popover::{ColorPopover, ColorPopoverProps};
pub use hsv::{Hsv, track_fraction};
pub use layers_panel::{
    LayerRow, LayersPanel, LayersPanelEvent, LayersPanelProps, drop_index, next_layer_name,
};
pub use shape_style::{
    MAP_PALETTE, MixedStyle, STROKE_PRESETS, SelectedShapes, ShapeStyle, StyleEdit,
};
pub use side_panels::{SidePanels, SidePanelsProps};
pub use status_bar::{StatusBar, StatusBarProps};
pub use style_bar::{StyleBar, StyleBarProps};
pub use title_bar::{TitleBar, TitleBarAccount, TitleBarHistory, TitleCrumb};
pub use tool_bar::{ToolBar, ToolBarProps};
