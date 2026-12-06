//! Geometria do mundo do mapa: a unidade é a célula do grid.

mod pixels_per_cell;
mod polygon;
mod shape;
mod snap;
mod world;
mod world_rect;

pub use pixels_per_cell::{PixelsPerCell, PixelsPerCellError};
pub use shape::{ShapeError, ShapeGeometry, ShapeView};
pub use snap::snap_to_grid;
pub use world::{CellCoord, WorldError, WorldPoint};
pub use world_rect::WorldRect;
