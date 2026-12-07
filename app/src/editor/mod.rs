//! O editor de mapas: viewport, câmera, ferramentas e painéis. A conta
//! mundo ↔ tela vive só em [`camera`].

pub mod camera;
pub mod fps_meter;
pub mod frame;
pub mod history_keys;
pub mod map_editing;
pub mod navigation_keys;
pub mod opening_editing;
pub mod opening_placing;
pub mod pan_gesture;
pub mod polygon_drawing;
pub mod selection_gesture;
pub mod shape_drawing;
pub mod stress_scene;
pub mod tool;
pub mod vertex_editing;
pub mod viewport;
pub mod wall_drawing;
pub mod wall_selection;
