//! Espelho e ordem sobre as formas selecionadas, sem UI; a conta da ordem e a
//! ação (teclas e botões) servem também às paredes.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{AreaFill, LayerId, ShapeId};
use daidalos_core::geometry::{MirrorAxis, ShapeError, WorldPoint};
use dioxus::prelude::{Key, Modifiers};

use crate::editor::object_placing::Mirror;
use crate::editor::object_selection::ObjectAction;
use crate::editor::selection_gesture::LayerSelection;

/// Espelhar ou mudar a ordem de formas e paredes selecionadas.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::shape_actions::ArrangeAction;
/// use dioxus::prelude::{Key, Modifiers};
///
/// let key = Key::Character("]".to_owned());
/// let action = ArrangeAction::from_key(&key, Modifiers::empty());
/// assert_eq!(action, Some(ArrangeAction::BringToFront));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrangeAction {
    /// Vira o conjunto em volta do centro da caixa da seleção.
    Mirror(Mirror),
    /// Passa a ser desenhado por cima dos outros da camada.
    BringToFront,
    /// Passa a ser desenhado por baixo dos outros da camada.
    SendToBack,
}

impl ArrangeAction {
    /// `X` e `Y` espelham, `]` e `[` mudam a ordem; com Ctrl, Meta ou Alt a
    /// tecla não é daqui.
    #[must_use]
    pub fn from_key(key: &Key, modifiers: Modifiers) -> Option<Self> {
        match ObjectAction::from_key(key, modifiers)? {
            ObjectAction::Mirror(axis) => Some(Self::Mirror(axis)),
            ObjectAction::BringToFront => Some(Self::BringToFront),
            ObjectAction::SendToBack => Some(Self::SendToBack),
            ObjectAction::Duplicate | ObjectAction::Delete => None,
        }
    }
}

/// O eixo do core para o espelho do editor.
pub(crate) const fn mirror_axis(mirror: Mirror) -> MirrorAxis {
    match mirror {
        Mirror::Horizontal => MirrorAxis::Horizontal,
        Mirror::Vertical => MirrorAxis::Vertical,
    }
}

/// As posições que levam `chosen` (na ordem de desenho) ao topo (`front`) ou
/// ao fundo dos `ids` da camada, sem trocar de ordem entre si; sem escolhidos
/// ou já lá, `None`.
pub(crate) fn arranged_order<Id: Copy + PartialEq>(
    ids: &[Id],
    chosen: Vec<Id>,
    front: bool,
) -> Option<Vec<(usize, Id)>> {
    let first = if front {
        ids.len().saturating_sub(chosen.len())
    } else {
        0
    };
    let there = ids.iter().skip(first).take(chosen.len());
    if chosen.is_empty() || there.eq(chosen.iter()) {
        return None;
    }
    Some((first..).zip(chosen).collect())
}

/// O comando de `action` sobre as formas selecionadas da camada `layer`; sem
/// seleção, ou já na ponta pedida, `None`.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::selection_gesture::LayerSelection;
/// use daidalos_app::editor::shape_actions::{ArrangeAction, shape_command};
/// use daidalos_core::document::LayerId;
///
/// let empty = LayerSelection { shapes: &[], selected: &[] };
/// assert_eq!(shape_command(ArrangeAction::SendToBack, LayerId::FIRST, empty), None);
/// ```
#[must_use]
pub fn shape_command(
    action: ArrangeAction,
    layer: LayerId,
    selection: LayerSelection<'_>,
) -> Option<EditCommand> {
    let chosen: Vec<&AreaFill> = (selection.shapes.iter())
        .filter(|shape| selection.selected.contains(&shape.id()))
        .collect();
    let front = match action {
        ArrangeAction::Mirror(mirror) => {
            let pivot = selection.bounds()?.center();
            return mirrored(layer, &chosen, mirror_axis(mirror), pivot);
        }
        ArrangeAction::BringToFront => true,
        ArrangeAction::SendToBack => false,
    };
    let ids: Vec<ShapeId> = selection.shapes.iter().map(AreaFill::id).collect();
    let chosen = chosen.iter().map(|shape| shape.id()).collect();
    let order = arranged_order(&ids, chosen, front)?;
    Some(EditCommand::ArrangeShapes { layer, order })
}

/// A recusa do core (ponto fora do mundo) fica no log e nada vira.
fn mirrored(
    layer: LayerId,
    chosen: &[&AreaFill],
    axis: MirrorAxis,
    pivot: WorldPoint,
) -> Option<EditCommand> {
    let shapes: Result<Vec<AreaFill>, ShapeError> = chosen
        .iter()
        .map(|shape| shape.mirrored(axis, pivot))
        .collect();
    match shapes {
        Ok(shapes) => Some(EditCommand::ReplaceShapes { layer, shapes }),
        Err(error) => {
            tracing::warn!(%error, ?axis, "shape mirror refused");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use daidalos_core::document::{AreaFill, Color, Paint, ShapeId};
    use daidalos_core::geometry::{ShapeGeometry, ShapeView, WorldPoint, WorldRect};
    use uuid::Uuid;

    use super::*;

    fn at(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).expect("finite")
    }

    fn id(number: u128) -> ShapeId {
        ShapeId::from_uuid(Uuid::from_u128(number))
    }

    fn filled(number: u128, geometry: ShapeGeometry) -> AreaFill {
        let paint = Paint::Solid(Color::rgb(1, 2, 3));
        AreaFill::new(id(number), geometry, Some(paint), None)
    }

    fn rect(number: u128, from: (f32, f32), to: (f32, f32)) -> AreaFill {
        let bounds = WorldRect::from_corners(at(from.0, from.1), at(to.0, to.1));
        filled(number, ShapeGeometry::rect(bounds).expect("valid rect"))
    }

    fn three() -> Vec<AreaFill> {
        vec![
            rect(1, (0.0, 0.0), (2.0, 2.0)),
            rect(2, (3.0, 0.0), (4.0, 1.0)),
            rect(3, (8.0, 5.0), (10.0, 6.0)),
        ]
    }

    fn command(
        action: ArrangeAction,
        shapes: &[AreaFill],
        selected: &[ShapeId],
    ) -> Option<EditCommand> {
        let selection = LayerSelection { shapes, selected };
        shape_command(action, LayerId::FIRST, selection)
    }

    fn replaced(found: Option<EditCommand>) -> Vec<AreaFill> {
        let Some(EditCommand::ReplaceShapes { shapes, .. }) = found else {
            unreachable!("expected ReplaceShapes, got {found:?}");
        };
        shapes
    }

    fn ordered(found: Option<EditCommand>) -> Vec<(usize, ShapeId)> {
        let Some(EditCommand::ArrangeShapes { order, .. }) = found else {
            unreachable!("expected ArrangeShapes, got {found:?}");
        };
        order
    }

    #[test]
    fn mirrors_around_the_center_of_the_selection_box() {
        let flip = ArrangeAction::Mirror(Mirror::Horizontal);
        let found = replaced(command(flip, &three(), &[id(1), id(2)]));
        let boxes: Vec<WorldRect> = found.iter().map(AreaFill::bounds).collect();
        assert_eq!(
            boxes,
            [
                WorldRect::from_corners(at(2.0, 0.0), at(4.0, 2.0)),
                WorldRect::from_corners(at(0.0, 0.0), at(1.0, 1.0)),
            ]
        );
        assert_eq!(found[0].id(), id(1));
    }

    #[test]
    fn mirrors_a_single_shape_in_place_even_off_the_grid() {
        let corners = vec![at(0.1, 0.0), at(1.3, 0.0), at(0.1, 1.0)];
        let lone = filled(7, ShapeGeometry::polygon(corners).expect("a triangle"));
        let flip = ArrangeAction::Mirror(Mirror::Horizontal);
        let found = replaced(command(flip, std::slice::from_ref(&lone), &[id(7)]));
        let (before, after) = (lone.bounds(), found[0].bounds());
        assert!((before.min().x() - after.min().x()).abs() < 1e-5);
        assert!((before.max().x() - after.max().x()).abs() < 1e-5);
        let ShapeView::Polygon(points) = found[0].geometry().shape().expect("a shape").view()
        else {
            unreachable!("a polygon stays a polygon");
        };
        assert!(
            points
                .iter()
                .any(|point| (point.x() - 1.3).abs() < 1e-5 && point.y() > 0.5)
        );
    }

    #[test]
    fn vertical_mirror_turns_top_and_bottom() {
        let flip = ArrangeAction::Mirror(Mirror::Vertical);
        let found = replaced(command(flip, &three(), &[id(1), id(2)]));
        assert_eq!(found[1].bounds().min(), at(3.0, 1.0));
    }

    #[test]
    fn to_front_and_to_back_keep_the_relative_order() {
        let chosen = [id(2), id(1)];
        let front = command(ArrangeAction::BringToFront, &three(), &chosen);
        assert_eq!(ordered(front), [(1, id(1)), (2, id(2))]);
        let back = command(ArrangeAction::SendToBack, &three(), &[id(3), id(2)]);
        assert_eq!(ordered(back), [(0, id(2)), (1, id(3))]);
    }

    #[test]
    fn already_at_the_asked_end_is_no_command() {
        let front = command(ArrangeAction::BringToFront, &three(), &[id(2), id(3)]);
        assert_eq!(front, None);
        let back = command(ArrangeAction::SendToBack, &three(), &[id(1)]);
        assert_eq!(back, None);
        let flip = ArrangeAction::Mirror(Mirror::Vertical);
        assert_eq!(command(flip, &three(), &[]), None);
    }

    #[test]
    fn only_lone_keys_are_actions() {
        let read =
            |text: &str, held| ArrangeAction::from_key(&Key::Character(text.to_owned()), held);
        let none = Modifiers::empty();
        assert_eq!(
            read("x", none),
            Some(ArrangeAction::Mirror(Mirror::Horizontal))
        );
        assert_eq!(
            read("Y", none),
            Some(ArrangeAction::Mirror(Mirror::Vertical))
        );
        assert_eq!(read("]", none), Some(ArrangeAction::BringToFront));
        assert_eq!(read("[", none), Some(ArrangeAction::SendToBack));
        assert_eq!(read("d", Modifiers::CONTROL), None);
        for held in [Modifiers::CONTROL, Modifiers::ALT, Modifiers::META] {
            for text in ["x", "y", "[", "]"] {
                assert_eq!(read(text, held), None, "{text} {held:?}");
            }
        }
    }
}
