//! A moldura do editor (design system, "Moldura do editor"): barra de título,
//! barra de ferramentas, painéis da direita, barra de estilo e minimapa sobre
//! o viewport e rodapé. A grade que junta as
//! partes com o viewport mora na tela (`routes::editor`).

mod area_bar;
mod arrange_buttons;
mod bar_number;
mod bar_slider;
mod color_popover;
mod export_area_bar;
mod export_dialog;
mod grid_control;
mod grid_popover;
mod hsv;
mod layers_panel;
mod light_bar;
mod lighting_panel;
mod minimap;
mod note_card;
mod notes_panel;
mod object_bar;
mod object_light_controls;
mod object_tint_controls;
mod objects_panel;
mod opening_style;
mod paint_bar;
mod scatter_bar;
mod shape_style;
mod side_panels;
mod status_bar;
mod style_bar;
mod texture_tab;
mod title_bar;
mod tool_bar;
mod wall_style;

pub use area_bar::{AreaBar, AreaBarProps, AreaShapeChoice, AreaShapeChoiceProps};
pub use color_popover::{ColorPopover, ColorPopoverProps};
pub use export_area_bar::{ExportAreaBar, ExportAreaBarAction, ExportAreaBarProps};
pub use export_dialog::{ExportDialog, ExportDialogEvent, ExportDialogProps};
pub use grid_control::{GridControl, GridControlProps};
pub use grid_popover::{GridPopover, GridPopoverProps};
pub use hsv::{Hsv, track_fraction};
pub use layers_panel::{
    LayerRow, LayersPanel, LayersPanelEvent, LayersPanelProps, drop_index, next_layer_name,
};
pub use light_bar::{LightBar, LightBarProps};
pub use lighting_panel::{LightingPanel, LightingPanelProps};
pub use minimap::{Minimap, MinimapProps};
pub(crate) use note_card::{NOTE_CARD_WIDTH_PX, NoteCard, NoteCardEvent};
pub use notes_panel::{NoteRow, NotesPanel, NotesPanelEvent, NotesPanelProps};
pub use object_bar::{ObjectBar, ObjectBarProps};
pub use object_light_controls::{ObjectLightControls, ObjectLightControlsProps};
pub use object_tint_controls::{ObjectTintControls, ObjectTintControlsProps};
pub use objects_panel::{
    ObjectChoice, ObjectsPanel, ObjectsPanelEvent, ObjectsPanelProps, ObjectsPanelState,
    ScatterSetEvent, ScatterSetsProblem, ScatterSetsView,
};
pub use opening_style::{OpeningStyleBar, OpeningStyleBarProps};
pub use paint_bar::{PaintBar, PaintBarProps, eraser_has_modes, mode_hint_key};
pub use scatter_bar::{ScatterBar, ScatterBarProps};
pub use shape_style::{
    MAP_PALETTE, MixedStyle, STROKE_PRESETS, SelectedShapes, ShapeStyle, StyleEdit,
};
pub use side_panels::{SidePanels, SidePanelsProps};
pub use status_bar::{StatusBar, StatusBarProps};
pub use style_bar::{StyleBar, StyleBarProps};
pub use title_bar::{TitleBar, TitleBarHistory, TitleCrumb};
pub use tool_bar::{ToolBar, ToolBarProps};
pub use wall_style::{WALL_PRESETS, WallStyle, WallStyleBar, WallStyleBarProps, WallStyleEdit};
