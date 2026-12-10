use super::LightBlockers;
use crate::document::{MapDocument, WallSegment};
use crate::geometry::WorldPoint;

/// A que distância da linha da parede a luz fica, em células.
const GAP: f32 = 0.15;
const ON_LINE: f32 = 1e-4;

/// Encosta uma luz posta sobre a parede: a 0,15 célula da linha, do lado de
/// `toward` (o cursor). Longe de parede, ou com `toward` também na linha, a
/// posição volta igual. Parede de camada oculta e vão de janela não contam.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{DocumentName, MapDocument};
/// use daidalos_core::geometry::WorldPoint;
/// use daidalos_core::lighting::nudge_off_walls;
///
/// let map = MapDocument::new(DocumentName::new("Cripta")?);
/// let spot = WorldPoint::new(1.0, 1.0)?;
/// assert_eq!(nudge_off_walls(spot, spot, &map), spot);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn nudge_off_walls(
    position: WorldPoint,
    toward: WorldPoint,
    document: &MapDocument,
) -> WorldPoint {
    LightBlockers::from_document(document)
        .wall_segments()
        .iter()
        .fold(position, |spot, segment| {
            off_segment(spot, toward, *segment)
        })
}

fn off_segment(spot: WorldPoint, toward: WorldPoint, wall: WallSegment) -> WorldPoint {
    let length = wall.length();
    let unit = (
        (wall.end.x() - wall.start.x()) / length,
        (wall.end.y() - wall.start.y()) / length,
    );
    let normal = (-unit.1, unit.0);
    let from_start = |at: WorldPoint, axis: (f32, f32)| {
        (at.x() - wall.start.x()) * axis.0 + (at.y() - wall.start.y()) * axis.1
    };
    let along = from_start(spot, unit);
    let height = from_start(spot, normal);
    let side = from_start(toward, normal);
    let beside = (-ON_LINE..=length + ON_LINE).contains(&along);
    if !beside || height.abs() >= GAP - ON_LINE || side.abs() <= ON_LINE {
        return spot;
    }
    let push = GAP.copysign(side) - height;
    spot.offset(normal.0 * push, normal.1 * push)
        .unwrap_or(spot)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{OpeningKind, Wall};
    use crate::lighting::test_support::{hide_all, map_with, opening, point, wall};

    fn horizontal() -> Wall {
        wall(1, &[(0.0, 0.0), (4.0, 0.0)], vec![])
    }

    fn nudged(walls: Vec<Wall>, position: (f32, f32), toward: (f32, f32)) -> (f32, f32) {
        let map = map_with(walls, vec![]);
        let to = nudge_off_walls(
            point(position.0, position.1),
            point(toward.0, toward.1),
            &map,
        );
        (to.x(), to.y())
    }

    fn assert_near(got: (f32, f32), x: f32, y: f32) {
        let off = (got.0 - x).abs().max((got.1 - y).abs());
        assert!(off < 1e-4, "got {got:?}, expected ({x}, {y})");
    }

    #[test]
    fn on_the_wall_it_moves_to_the_side_of_the_cursor() {
        assert_near(
            nudged(vec![horizontal()], (1.0, 0.0), (1.2, 0.4)),
            1.0,
            0.15,
        );
        assert_near(
            nudged(vec![horizontal()], (1.0, 0.0), (1.2, -0.4)),
            1.0,
            -0.15,
        );
    }

    #[test]
    fn closer_than_the_gap_it_is_pushed_out_to_the_gap() {
        assert_near(
            nudged(vec![horizontal()], (1.0, 0.05), (1.0, 0.05)),
            1.0,
            0.15,
        );
    }

    #[test]
    fn away_from_walls_it_stays() {
        assert_near(
            nudged(vec![horizontal()], (1.0, 0.5), (1.0, -1.0)),
            1.0,
            0.5,
        );
        assert_near(nudged(vec![horizontal()], (6.0, 0.0), (6.0, 1.0)), 6.0, 0.0);
    }

    #[test]
    fn with_the_cursor_on_the_line_it_stays() {
        assert_near(nudged(vec![horizontal()], (1.0, 0.0), (3.0, 0.0)), 1.0, 0.0);
    }

    #[test]
    fn in_a_corner_it_moves_off_both_walls() {
        let corner = wall(1, &[(4.0, 0.0), (0.0, 0.0), (0.0, 4.0)], vec![]);
        assert_near(nudged(vec![corner], (0.0, 0.0), (0.5, 0.5)), 0.15, 0.15);
    }

    #[test]
    fn a_door_counts_as_wall_and_a_window_gap_does_not() {
        let with = |kind| vec![wall(1, &[(0.0, 0.0), (4.0, 0.0)], vec![opening(kind)])];
        assert_near(
            nudged(with(OpeningKind::Door), (2.0, 0.0), (2.0, 1.0)),
            2.0,
            0.15,
        );
        assert_near(
            nudged(with(OpeningKind::Window), (2.0, 0.0), (2.0, 1.0)),
            2.0,
            0.0,
        );
    }

    #[test]
    fn a_hidden_wall_does_not_push() {
        let mut map = map_with(vec![horizontal()], vec![]);
        hide_all(&mut map);
        let spot = point(1.0, 0.0);
        assert_eq!(nudge_off_walls(spot, point(1.0, 1.0), &map), spot);
    }
}
