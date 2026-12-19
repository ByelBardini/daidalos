//! Espelho e ordem sobre as paredes selecionadas, sem UI. As portas e janelas
//! viram junto com a parede.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{LayerId, Wall, WallId, WallMirrorError};
use daidalos_core::geometry::{MirrorAxis, WorldPoint};

use crate::editor::shape_actions::{ArrangeAction, arranged_order, mirror_axis};
use crate::editor::wall_selection::{WallSelection, selection_bounds};

/// O comando de `action` sobre as paredes `chosen` da camada `layer`; sem
/// seleção, ou já na ponta pedida, `None`.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::shape_actions::ArrangeAction;
/// use daidalos_app::editor::wall_actions::wall_command;
/// use daidalos_core::document::LayerId;
///
/// let none = wall_command(ArrangeAction::BringToFront, LayerId::FIRST, &[], &[]);
/// assert_eq!(none, None);
/// ```
#[must_use]
pub fn wall_command(
    action: ArrangeAction,
    layer: LayerId,
    walls: &[Wall],
    chosen: &[WallId],
) -> Option<EditCommand> {
    let picked: Vec<&Wall> = (walls.iter())
        .filter(|wall| chosen.contains(&wall.id()))
        .collect();
    let front = match action {
        ArrangeAction::Mirror(mirror) => {
            let whole = WallSelection {
                walls: chosen.to_vec(),
                openings: Vec::new(),
            };
            let pivot = selection_bounds(walls, &whole)?.center();
            return mirrored(layer, &picked, mirror_axis(mirror), pivot);
        }
        ArrangeAction::BringToFront => true,
        ArrangeAction::SendToBack => false,
    };
    let ids: Vec<WallId> = walls.iter().map(Wall::id).collect();
    let picked = picked.iter().map(|wall| wall.id()).collect();
    let order = arranged_order(&ids, picked, front)?;
    Some(EditCommand::ArrangeWalls { layer, order })
}

/// A recusa do core (ponto fora do mundo) fica no log e nada vira.
fn mirrored(
    layer: LayerId,
    picked: &[&Wall],
    axis: MirrorAxis,
    pivot: WorldPoint,
) -> Option<EditCommand> {
    let walls: Result<Vec<Wall>, WallMirrorError> = picked
        .iter()
        .map(|wall| wall.mirrored(axis, pivot))
        .collect();
    match walls {
        Ok(walls) => Some(EditCommand::ReplaceWalls { layer, walls }),
        Err(error) => {
            tracing::warn!(%error, ?axis, "wall mirror refused");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use daidalos_core::document::{
        Color, Opening, OpeningId, OpeningKind, OpeningSprite, OpeningWidth, Paint,
        SegmentFraction, WallThickness,
    };
    use daidalos_core::geometry::WorldPoint;
    use uuid::Uuid;

    use super::*;
    use crate::editor::object_placing::Mirror;

    fn at(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).expect("finite")
    }

    fn id(number: u128) -> WallId {
        WallId::from_uuid(Uuid::from_u128(number))
    }

    fn door() -> Opening {
        Opening {
            id: OpeningId::from_uuid(Uuid::from_u128(9)),
            kind: OpeningKind::Door,
            segment: 0,
            center: SegmentFraction::new(0.25).expect("in range"),
            width: OpeningWidth::new(1.0).expect("in range"),
            sprite: OpeningSprite::default_for(OpeningKind::Door),
            open: false,
            flip_x: false,
            flip_y: false,
        }
    }

    fn wall(number: u128, from: (f32, f32), to: (f32, f32), openings: Vec<Opening>) -> Wall {
        Wall::new(
            id(number),
            vec![at(from.0, from.1), at(to.0, to.1)],
            false,
            WallThickness::DEFAULT,
            Paint::Solid(Color::rgb(1, 2, 3)),
            openings,
        )
        .expect("valid wall")
    }

    fn three() -> Vec<Wall> {
        vec![
            wall(1, (0.0, 0.0), (4.0, 0.0), vec![door()]),
            wall(2, (6.0, 2.0), (8.0, 2.0), Vec::new()),
            wall(3, (0.0, 9.0), (1.0, 9.0), Vec::new()),
        ]
    }

    fn command(action: ArrangeAction, chosen: &[WallId]) -> Option<EditCommand> {
        wall_command(action, LayerId::SECOND, &three(), chosen)
    }

    #[test]
    fn mirrors_around_the_selection_center_taking_the_openings() {
        let flip = ArrangeAction::Mirror(Mirror::Horizontal);
        let found = command(flip, &[id(1), id(2)]);
        let Some(EditCommand::ReplaceWalls { layer, walls }) = found else {
            unreachable!("expected ReplaceWalls, got {found:?}");
        };
        assert_eq!(layer, LayerId::SECOND);
        let xs = |wall: &Wall| [wall.points()[0].x(), wall.points()[1].x()];
        for (found, expected) in xs(&walls[0]).into_iter().zip([8.0, 4.0]) {
            assert!((found - expected).abs() < 1e-5, "{found} != {expected}");
        }
        for (found, expected) in xs(&walls[1]).into_iter().zip([2.0, 0.0]) {
            assert!((found - expected).abs() < 1e-5, "{found} != {expected}");
        }
        assert!(walls[0].openings()[0].flip_y);
        assert_eq!(walls.len(), 2);
    }

    #[test]
    fn to_front_and_to_back_keep_the_relative_order() {
        let front = command(ArrangeAction::BringToFront, &[id(2), id(1)]);
        let Some(EditCommand::ArrangeWalls { order, .. }) = front else {
            unreachable!("expected ArrangeWalls, got {front:?}");
        };
        assert_eq!(order, [(1, id(1)), (2, id(2))]);
    }

    #[test]
    fn already_at_the_asked_end_or_nothing_chosen_is_no_command() {
        assert_eq!(command(ArrangeAction::SendToBack, &[id(1)]), None);
        assert_eq!(command(ArrangeAction::BringToFront, &[id(3)]), None);
        assert_eq!(command(ArrangeAction::Mirror(Mirror::Vertical), &[]), None);
    }
}
