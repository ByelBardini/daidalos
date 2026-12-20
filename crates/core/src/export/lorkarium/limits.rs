//! O que o arquivo leva, medido antes de desenhar, e os tetos do Lorkarium.

use super::clip::Frame;
use super::lights::{LightItem, areas_left_out, light_items};
use super::tokens::{Tokens, tokens_of};
use super::walls::{ItemKind, WallItem, wall_items};
use super::{LorkariumError, LorkariumSummary};
use crate::document::{ExportArea, MapDocument};
use crate::export::{ExportOptions, ImageSize, export_region};
use crate::geometry::PixelsPerCell;

/// Casas por lado do maior grid do Lorkarium.
const MOST_CELLS: u32 = 100;
const MOST_WALLS: usize = 500;
const MOST_SEGMENTS: usize = 4000;
const MOST_LIGHTS: usize = 100;
const MOST_TOKENS: usize = 500;
const MOST_TOKEN_IMAGES: usize = 100;
/// O maior lado do fundo que o Lorkarium guarda, em pixels.
const LONGEST_SIDE: f32 = 4096.0;

/// Tudo do arquivo menos o fundo.
pub(super) struct Contents {
    pub(super) area: ExportArea,
    pub(super) pixels_per_cell: PixelsPerCell,
    pub(super) walls: Vec<WallItem>,
    pub(super) lights: Vec<LightItem>,
    pub(super) tokens: Tokens,
}

impl Contents {
    pub(super) fn of(map: &MapDocument, options: &ExportOptions) -> Result<Self, LorkariumError> {
        let area = export_region(map, options)?;
        let (columns, rows) = (area.columns(), area.rows());
        let longest = u16::try_from(columns.max(rows)).ok();
        let Some(longest) = longest.filter(|&side| u32::from(side) <= MOST_CELLS) else {
            return Err(LorkariumError::TooManyCells { columns, rows });
        };
        let ceiling = LONGEST_SIDE / f32::from(longest);
        let pixels = options.pixels_per_cell.get().min(ceiling);
        let frame = Frame::of(area);
        let contents = Self {
            area,
            pixels_per_cell: PixelsPerCell::clamped(pixels),
            walls: wall_items(map, &options.layers, frame),
            lights: light_items(map, &options.layers, frame),
            tokens: tokens_of(map, &options.layers, &options.token_layers, area),
        };
        contents.within_ceilings()?;
        Ok(contents)
    }

    fn within_ceilings(&self) -> Result<(), LorkariumError> {
        let walls = self.walls.len();
        if walls > MOST_WALLS {
            return Err(LorkariumError::TooManyWalls { walls });
        }
        let segments = self.walls.iter().map(WallItem::segments).sum();
        if segments > MOST_SEGMENTS {
            return Err(LorkariumError::TooManySegments { segments });
        }
        let lights = self.lights.len();
        if lights > MOST_LIGHTS {
            return Err(LorkariumError::TooManyLights { lights });
        }
        self.tokens_within_ceilings()
    }

    fn tokens_within_ceilings(&self) -> Result<(), LorkariumError> {
        let (tokens, images) = (self.tokens.plans.len(), self.tokens.looks);
        if tokens > MOST_TOKENS {
            return Err(LorkariumError::TooManyTokens { tokens });
        }
        if images > MOST_TOKEN_IMAGES {
            return Err(LorkariumError::TooManyTokenImages { images });
        }
        Ok(())
    }

    pub(super) fn summary(&self, map: &MapDocument, options: &ExportOptions) -> LorkariumSummary {
        let count = |kind| self.walls.iter().filter(|wall| wall.kind == kind).count();
        let left_out = areas_left_out(map, &options.layers, self.area);
        LorkariumSummary {
            columns: self.area.columns(),
            rows: self.area.rows(),
            pixels_per_cell: self.pixels_per_cell,
            size: ImageSize::of(self.area, self.pixels_per_cell),
            walls: count(ItemKind::Wall),
            doors: count(ItemKind::Door),
            windows: count(ItemKind::Grate),
            lights: self.lights.len(),
            tokens: self.tokens.plans.len(),
            light_areas: left_out.light_areas,
            magic_darkness: left_out.magic_darkness,
        }
    }
}
