//! O documento do mapa (`MapDocument`), a migração do esquema e os valores
//! gravados nele: nome, cor, aparência do grid, camadas e formas.

mod area_fill;
mod color;
mod grid;
mod ids;
mod layer;
mod map_document;
mod migration;
mod paint;
mod texture_ref;

pub use area_fill::{AreaFill, ShapeStroke, StrokeWidth, StrokeWidthError};
pub use color::{Color, ColorError};
pub use grid::{
    GridError, GridLineStyle, GridSettings, GridThickness, MAP_BACKGROUND_DEFAULT, Opacity,
};
pub use ids::{LayerId, ShapeId};
pub use layer::{Layer, LayerContent, LayerName, LayerNameError};
pub use map_document::{
    DocumentName, DocumentNameError, MapDocument, MapDocumentError, SchemaVersion,
};
pub use migration::MigrationError;
pub use paint::Paint;
pub use texture_ref::{ContentHash, TextureError, TextureId, TextureRef, TextureScale};
