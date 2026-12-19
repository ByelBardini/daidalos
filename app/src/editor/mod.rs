//! O editor de mapas: viewport, câmera, ferramentas e painéis. A conta
//! mundo ↔ tela vive só em [`camera`].

pub mod area_drawing;
pub mod brush_stroke;
pub mod camera;
pub mod cell_painting;
pub mod clipboard;
pub mod erasing;
pub mod export_area_gesture;
pub mod export_options;
pub mod fps_meter;
pub mod frame;
pub mod grouping;
pub mod history_keys;
pub mod light_placing;
pub mod light_selection;
pub mod map_editing;
pub mod navigation_keys;
pub(crate) mod note_draft;
pub(crate) mod note_gesture;
pub mod object_placing;
pub mod object_selection;
pub mod opening_editing;
pub mod opening_placing;
pub mod paint_settings;
pub mod pan_gesture;
pub mod polygon_drawing;
pub mod scatter_painting;
pub mod selection_gesture;
pub mod shape_actions;
pub mod shape_drawing;
pub mod stress_scene;
pub mod tool;
pub mod vertex_editing;
pub mod viewport;
pub mod wall_actions;
pub mod wall_drawing;
pub mod wall_selection;

/// Quantas imagens de objeto entraram no cache desde que o editor abriu. O
/// documento não muda numa importação, então quem desenha um objeto ausente lê
/// este sinal do contexto para se redesenhar.
#[derive(Clone, Copy)]
pub(crate) struct ObjectImports(pub(crate) dioxus::prelude::Signal<u32>);
