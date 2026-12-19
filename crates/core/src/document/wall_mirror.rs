//! O espelho da parede com as portas e janelas dela.

use thiserror::Error;

use super::opening::Opening;
use super::wall::{Wall, WallError};
use crate::geometry::{AffineMap, MirrorAxis, WorldError, WorldPoint};

/// Por que o espelho de uma parede foi recusado.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::WallMirrorError;
/// use daidalos_core::geometry::WorldPoint;
///
/// let refused = WallMirrorError::from(WorldPoint::new(f32::INFINITY, 0.0).unwrap_err());
/// assert_eq!(refused.to_string(), "world point must have finite coordinates, got (inf, 0)");
/// ```
#[derive(Debug, Clone, PartialEq, Error)]
pub enum WallMirrorError {
    /// Algum ponto sairia do alcance de `f32`.
    #[error(transparent)]
    Point(#[from] WorldError),
    /// A parede refletida não passa no construtor.
    #[error(transparent)]
    Wall(#[from] WallError),
}

impl Wall {
    /// A parede refletida em volta do eixo que passa por `pivot`. Os pontos
    /// guardam a ordem, então `segment`, `center` e `flip_x` das aberturas não
    /// mudam; o reflexo troca o lado da normal, então `flip_y` inverte.
    ///
    /// # Errors
    ///
    /// [`WallMirrorError`] quando algum ponto sairia do alcance ou o
    /// arredondamento tornaria a parede inválida.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{Color, Paint, Wall, WallId, WallThickness};
    /// use daidalos_core::geometry::{MirrorAxis, WorldPoint};
    /// use uuid::Uuid;
    ///
    /// let points = vec![WorldPoint::new(0.0, 0.0)?, WorldPoint::new(4.0, 0.0)?];
    /// let stone = Paint::Solid(Color::rgb(0x5b, 0x56, 0x4d));
    /// let id = WallId::from_uuid(Uuid::nil());
    /// let wall = Wall::new(id, points, false, WallThickness::DEFAULT, stone, vec![])?;
    /// let flipped = wall.mirrored(MirrorAxis::Horizontal, WorldPoint::new(5.0, 0.0)?)?;
    /// assert_eq!(flipped.points()[0], WorldPoint::new(10.0, 0.0)?);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn mirrored(&self, axis: MirrorAxis, pivot: WorldPoint) -> Result<Self, WallMirrorError> {
        let map = AffineMap::mirroring(axis, pivot);
        let points = self.points().iter().map(|&point| map.apply(point));
        let openings = self.openings().iter().map(|opening| Opening {
            flip_y: !opening.flip_y,
            ..opening.clone()
        });
        let wall = Self::new(
            self.id(),
            points.collect::<Result<_, _>>()?,
            self.is_closed(),
            self.thickness(),
            self.paint().clone(),
            openings.collect(),
        )?;
        Ok(wall.with_group(self.group()))
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::document::{
        Color, GroupId, OpeningId, OpeningKind, OpeningSprite, OpeningWidth, Paint,
        SegmentFraction, WallId, WallThickness,
    };
    use crate::geometry::{OpeningLayout, SpriteSlice, opening_layout};

    fn point(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).unwrap()
    }

    fn door(open: bool, flip_y: bool) -> Opening {
        Opening {
            id: OpeningId::from_uuid(Uuid::from_u128(2)),
            kind: OpeningKind::Door,
            segment: 1,
            center: SegmentFraction::new(0.25).unwrap(),
            width: OpeningWidth::new(1.0).unwrap(),
            sprite: OpeningSprite::DoorWood,
            open,
            flip_x: true,
            flip_y,
        }
    }

    fn wall(opening: Opening) -> Wall {
        let points = vec![point(0.0, 0.0), point(1.0, 1.0), point(7.0, 4.0)];
        let paint = Paint::Solid(Color::rgb(0, 0, 0));
        let id = WallId::from_uuid(Uuid::from_u128(1));
        let group = Some(GroupId::from_uuid(Uuid::from_u128(3)));
        Wall::new(
            id,
            points,
            false,
            WallThickness::DEFAULT,
            paint,
            vec![opening],
        )
        .unwrap()
        .with_group(group)
    }

    fn mirrored(wall: &Wall) -> Wall {
        wall.mirrored(MirrorAxis::Horizontal, point(5.0, 0.0))
            .unwrap()
    }

    fn layout_of(wall: &Wall) -> OpeningLayout {
        opening_layout(wall, &wall.openings()[0]).unwrap()
    }

    fn assert_reflected(found: WorldPoint, original: WorldPoint) {
        let expected = (10.0 - original.x(), original.y());
        let near = (found.x() - expected.0).abs() < 1e-4 && (found.y() - expected.1).abs() < 1e-4;
        assert!(near, "{found:?} != {expected:?}");
    }

    /// Os quatro cantos do quadro unitário, um a um.
    fn assert_reflected_slice(found: SpriteSlice, original: SpriteSlice) {
        for (across, down) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            let at = |slice: SpriteSlice| slice.at(across, down).unwrap();
            assert_reflected(at(found), at(original));
        }
    }

    #[test]
    fn mirrored_wall_keeps_segment_center_flip_x_and_group_and_inverts_flip_y() {
        let found = mirrored(&wall(door(false, false)));
        assert_eq!(
            found.points(),
            [point(10.0, 0.0), point(9.0, 1.0), point(3.0, 4.0)]
        );
        assert_eq!(found.openings(), [door(false, true)]);
        assert_eq!(found.group(), wall(door(false, false)).group());
    }

    #[test]
    fn mirrored_wall_twice_is_the_original() {
        let original = wall(door(true, false));
        assert_eq!(mirrored(&mirrored(&original)), original);
    }

    #[test]
    fn layout_of_the_mirrored_door_is_the_reflection_closed_and_open() {
        for (open, flip_y) in [(false, false), (false, true), (true, false), (true, true)] {
            let original = wall(door(open, flip_y));
            let (before, after) = (layout_of(&original), layout_of(&mirrored(&original)));
            assert_eq!(before.slices.len(), after.slices.len());
            for (was, is) in before.slices.iter().zip(&after.slices) {
                assert_reflected_slice(*is, *was);
            }
            assert_reflected(after.bounds.center(), before.bounds.center());
        }
    }

    #[test]
    fn wall_mirrored_out_of_range_is_refused() {
        let refused = wall(door(false, false)).mirrored(MirrorAxis::Horizontal, point(3e38, 0.0));
        assert!(
            matches!(refused, Err(WallMirrorError::Point(_))),
            "{refused:?}"
        );
    }
}
