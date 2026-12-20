//! Geometria do mundo do mapa: a unidade é a célula do grid.

mod opening_layout;
mod oriented_box;
mod pixels_per_cell;
mod polygon;
mod polyline;
mod scatter;
mod shape;
mod snap;
mod wall_hit;
mod wall_pieces;
mod world;
mod world_rect;

pub use opening_layout::{OpeningLayout, SpriteSlice, opening_layout};
pub use oriented_box::OrientedBox;
pub use pixels_per_cell::{PixelsPerCell, PixelsPerCellError};
pub(crate) use polyline::{distance_to_polyline, distance_to_ring};
pub use scatter::{
    MAX_SCATTER_PER_STROKE, ScatterError, ScatterPlacement, ScatterSettings, scatter_along,
};
pub(crate) use shape::AffineMap;
pub use shape::{MirrorAxis, ShapeError, ShapeGeometry, ShapeView};
pub use snap::snap_to_grid;
pub use wall_hit::{OpeningSlot, SegmentHit, nearest_segment, slot_along};
pub(crate) use wall_pieces::opening_gap;
pub use wall_pieces::wall_pieces;
pub use world::{CellCoord, WorldError, WorldPoint};
pub use world_rect::WorldRect;
