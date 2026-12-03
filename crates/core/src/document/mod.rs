//! O documento do mapa (`MapDocument`), a migração do esquema e os valores
//! gravados nele: nome, cor e aparência do grid.

mod color;
mod grid;
mod map_document;
mod migration;

pub use color::{Color, ColorError};
pub use grid::{
    GridError, GridLineStyle, GridSettings, GridThickness, MAP_BACKGROUND_DEFAULT, Opacity,
};
pub use map_document::{DocumentName, DocumentNameError, MapDocument, SchemaVersion};
pub use migration::MigrationError;
