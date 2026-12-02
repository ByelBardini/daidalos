//! Valores gravados no documento do mapa: cor e aparência do grid.

mod color;
mod grid;

pub use color::{Color, ColorError};
pub use grid::{
    GridError, GridLineStyle, GridSettings, GridThickness, MAP_BACKGROUND_DEFAULT, Opacity,
};
