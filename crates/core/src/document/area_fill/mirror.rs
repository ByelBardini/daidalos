//! O espelho de um item do Chão: a área coberta e os recortes da borracha.

use super::AreaFill;
use super::erasure::carried;
use crate::document::floor_geometry::{CellSet, FloorGeometry};
use crate::geometry::{AffineMap, CellCoord, MirrorAxis, ShapeError, WorldError, WorldPoint};

impl AreaFill {
    /// O item refletido em volta do eixo que passa por `pivot`: cobertura e
    /// recortes juntos; pintura e grupo não mudam (a textura segue ancorada
    /// no mapa). Numa mancha de células o eixo vai para a meia célula mais
    /// próxima, senão a mancha refletida não seria de células.
    ///
    /// # Errors
    ///
    /// [`ShapeError::World`] quando algum ponto ou célula sairia do alcance; o
    /// erro do construtor quando o arredondamento achataria a forma.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{AreaFill, ShapeId};
    /// use daidalos_core::geometry::{MirrorAxis, ShapeGeometry, WorldPoint};
    /// use uuid::Uuid;
    ///
    /// let well = ShapeGeometry::ellipse(WorldPoint::new(1.0, 1.0)?, 1.0, 1.0)?;
    /// let fill = AreaFill::new(ShapeId::from_uuid(Uuid::nil()), well, None, None);
    /// let flipped = fill.mirrored(MirrorAxis::Horizontal, WorldPoint::new(3.0, 0.0)?)?;
    /// assert_eq!(flipped.bounds().min(), WorldPoint::new(4.0, 0.0)?);
    /// # Ok::<(), daidalos_core::geometry::ShapeError>(())
    /// ```
    pub fn mirrored(&self, axis: MirrorAxis, pivot: WorldPoint) -> Result<Self, ShapeError> {
        let pivot = match self.geometry {
            FloorGeometry::Cells(_) => on_half_cell(pivot)?,
            FloorGeometry::Shape(_) | FloorGeometry::Brush(_) => pivot,
        };
        let map = AffineMap::mirroring(axis, pivot);
        let geometry = match &self.geometry {
            FloorGeometry::Shape(shape) => shape.mirrored(axis, pivot)?.into(),
            FloorGeometry::Brush(path) => FloorGeometry::Brush(carried(path, &map)?),
            FloorGeometry::Cells(set) => FloorGeometry::Cells(mirrored_cells(set, axis, pivot)?),
        };
        let erasures = self.erasures.iter().map(|cut| carried(cut, &map));
        Ok(Self {
            geometry,
            erasures: erasures.collect::<Result<_, _>>()?,
            ..self.clone()
        })
    }
}

/// O pivô levado à meia célula mais próxima: só assim célula vira célula.
fn on_half_cell(pivot: WorldPoint) -> Result<WorldPoint, WorldError> {
    let half = |value: f32| (value * 2.0).round() / 2.0;
    WorldPoint::new(half(pivot.x()), half(pivot.y()))
}

/// Cada célula `n` do eixo vai para `2 × pivô − n − 1`; `pivot` já vem na
/// meia célula.
fn mirrored_cells(
    set: &CellSet,
    axis: MirrorAxis,
    pivot: WorldPoint,
) -> Result<CellSet, WorldError> {
    let twice = CellCoord::containing(WorldPoint::new(pivot.x() * 2.0, pivot.y() * 2.0)?)?;
    let out_of_range = WorldError::OutOfCellRange {
        x: pivot.x(),
        y: pivot.y(),
    };
    let across = |sum: i32, at: i32| sum.checked_sub(at)?.checked_sub(1);
    let cells = set.cells().iter().map(|cell| {
        let (x, y) = match axis {
            MirrorAxis::Horizontal => (across(twice.x(), cell.x()), Some(cell.y())),
            MirrorAxis::Vertical => (Some(cell.x()), across(twice.y(), cell.y())),
        };
        Ok(CellCoord::new(
            x.ok_or(out_of_range)?,
            y.ok_or(out_of_range)?,
        ))
    });
    Ok(distinct_set(cells.collect::<Result<_, WorldError>>()?))
}

#[expect(
    clippy::expect_used,
    reason = "o reflexo leva células distintas a células distintas, uma a uma"
)]
fn distinct_set(cells: Vec<CellCoord>) -> CellSet {
    CellSet::new(cells).expect("mirroring keeps the cells distinct and >= 1")
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::document::{
        BrushPath, BrushWidth, Color, GroupId, Paint, Rotation, ShapeId, Softness, TextureId,
        TextureOffset, TextureRef, TextureScale,
    };
    use crate::geometry::{ShapeGeometry, WorldRect};

    fn point(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).unwrap()
    }

    fn square(x: f32) -> ShapeGeometry {
        let bounds = WorldRect::from_corners(point(x, 0.0), point(x + 2.0, 2.0));
        ShapeGeometry::rect(bounds).unwrap()
    }

    fn path(x: f32) -> BrushPath {
        let width = BrushWidth::new(0.5).unwrap();
        let softness = Softness::new(0.0).unwrap();
        BrushPath::new(vec![point(x, 1.0)], width, softness).unwrap()
    }

    fn textured() -> Paint {
        Paint::Texture {
            texture: TextureRef::Builtin {
                id: TextureId::new("pedra-lisa").unwrap(),
            },
            scale: TextureScale::DEFAULT,
            fallback: Color::rgb(1, 2, 3),
            rotation: Rotation::default(),
            offset: TextureOffset::new(1.0, 0.5).unwrap(),
        }
    }

    fn fill(geometry: impl Into<FloorGeometry>) -> AreaFill {
        AreaFill::new(
            ShapeId::from_uuid(Uuid::from_u128(1)),
            geometry,
            Some(textured()),
            None,
        )
    }

    fn cells(cells: &[(i32, i32)]) -> CellSet {
        CellSet::new(cells.iter().map(|&(x, y)| CellCoord::new(x, y)).collect()).unwrap()
    }

    #[test]
    fn erasures_and_group_follow_the_shape_and_the_texture_stays() {
        let group = Some(GroupId::from_uuid(Uuid::from_u128(7)));
        let original = fill(square(0.0)).erased(path(0.5)).with_group(group);
        let found = original
            .mirrored(MirrorAxis::Horizontal, point(4.0, 0.0))
            .unwrap();
        let expected = fill(square(6.0)).erased(path(7.5)).with_group(group);
        assert_eq!(found, expected);
    }

    #[test]
    fn brush_stroke_mirrors_its_points() {
        let found = fill(FloorGeometry::Brush(path(1.0)))
            .mirrored(MirrorAxis::Horizontal, point(3.0, 0.0))
            .unwrap();
        assert_eq!(found, fill(FloorGeometry::Brush(path(5.0))));
    }

    #[test]
    fn cell_patch_mirrors_cell_by_cell() {
        let original = fill(FloorGeometry::Cells(cells(&[(0, 0), (1, 2)])));
        let across = original
            .mirrored(MirrorAxis::Horizontal, point(2.5, 0.0))
            .unwrap();
        let down = original
            .mirrored(MirrorAxis::Vertical, point(0.0, 1.5))
            .unwrap();
        assert_eq!(across, fill(FloorGeometry::Cells(cells(&[(4, 0), (3, 2)]))));
        assert_eq!(down, fill(FloorGeometry::Cells(cells(&[(0, 2), (1, 0)]))));
    }

    #[test]
    fn cell_patch_snaps_the_axis_to_the_half_cell_and_erasures_go_with_it() {
        let original = fill(FloorGeometry::Cells(cells(&[(0, 0)]))).erased(path(0.25));
        let found = original
            .mirrored(MirrorAxis::Horizontal, point(2.1, 0.0))
            .unwrap();
        let expected = fill(FloorGeometry::Cells(cells(&[(3, 0)]))).erased(path(3.75));
        assert_eq!(found, expected);
    }

    #[test]
    fn mirrored_twice_is_the_original_item() {
        let pivot = point(2.1, -0.75);
        let original = fill(FloorGeometry::Cells(cells(&[(0, 0), (1, 2)]))).erased(path(0.25));
        for axis in [MirrorAxis::Horizontal, MirrorAxis::Vertical] {
            let once = original.mirrored(axis, pivot).unwrap();
            assert_eq!(once.mirrored(axis, pivot).unwrap(), original, "{axis:?}");
        }
    }

    #[test]
    fn cell_patch_that_would_leave_the_cell_range_is_refused() {
        let original = fill(FloorGeometry::Cells(cells(&[(0, 0)])));
        let refused = original.mirrored(MirrorAxis::Horizontal, point(3e9, 0.0));
        assert!(matches!(refused, Err(ShapeError::World(_))), "{refused:?}");
    }
}
