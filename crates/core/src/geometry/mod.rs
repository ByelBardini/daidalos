//! Geometria do mundo do mapa: a unidade é a célula do grid.

mod pixels_per_cell;
mod world;

pub use pixels_per_cell::{PixelsPerCell, PixelsPerCellError};
pub use world::{CellCoord, WorldError, WorldPoint};
