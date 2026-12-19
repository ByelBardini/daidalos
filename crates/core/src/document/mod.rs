//! O documento do mapa (`MapDocument`), a migração do esquema e os valores
//! gravados nele: nome, cor, aparência do grid, camadas, formas e área de exportação.

mod area_fill;
mod brush;
mod color;
mod export_area;
mod floor_geometry;
mod grid;
mod ids;
mod layer;
mod lighting;
mod map_document;
mod migration;
mod notes;
mod object_ref;
mod opening;
mod paint;
mod placed_object;
mod texture_ref;
mod tint;
mod wall;
mod wall_cut;
mod wall_edit;
mod wall_mirror;

pub use area_fill::{AreaFill, ShapeStroke, StrokeWidth, StrokeWidthError};
pub use brush::{BrushError, BrushPath, BrushWidth, SoftEdge, Softness};
pub use color::{Color, ColorError};
pub use export_area::{ExportArea, ExportAreaError};
pub use floor_geometry::{CellSet, CellSetError, FloorGeometry};
pub use grid::{
    GridError, GridLineStyle, GridSettings, GridThickness, MAP_BACKGROUND_DEFAULT, Opacity,
};
pub use ids::{AreaId, GroupId, LayerId, LightId, NoteId, ObjectId, OpeningId, ShapeId, WallId};
pub use layer::{Layer, LayerContent, LayerName, LayerNameError};
pub use lighting::{
    Ambient, AreaEffect, Darkness, LightArea, LightIntensity, LightRadius, LightSoftness,
    LightSource, LightingError, LightingSettings, PointLight,
};
pub use map_document::{
    DocumentName, DocumentNameError, MapDocument, MapDocumentError, SchemaVersion,
};
pub use migration::MigrationError;
pub use notes::{
    Note, NoteIcon, NoteText, NoteTextError, NumberedNote, OutlineStep, numbered_notes,
};
pub use object_ref::{ObjectAssetId, ObjectRef};
pub use opening::{
    Opening, OpeningKind, OpeningSprite, OpeningWidth, OpeningWidthError, SegmentFraction,
    SegmentFractionError,
};
pub use paint::Paint;
pub use placed_object::{ObjectError, ObjectScale, ObjectSize, PlacedObject, Rotation};
pub use texture_ref::{
    ContentHash, TextureError, TextureId, TextureOffset, TextureRef, TextureScale,
};
pub use tint::{Tint, TintStrength, TintStrengthError};
pub use wall::{Wall, WallError, WallSegment, WallThickness, WallThicknessError};
pub use wall_edit::{OpeningSpan, WallEditError};
pub use wall_mirror::WallMirrorError;
