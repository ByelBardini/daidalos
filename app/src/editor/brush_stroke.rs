//! O arraste do Pincel, sem UI: os pontos por onde o cursor passou (ralos o
//! bastante para o traço não crescer sem fim), o item em andamento e o comando
//! do botão solto. A Borracha junta os pontos pela mesma [`StrokeTrail`].

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    AreaFill, BrushPath, BrushWidth, FloorGeometry, LayerId, Paint, ShapeId, Softness,
};
use daidalos_core::geometry::WorldPoint;

use crate::editor::paint_settings::PaintSettings;

/// A menor distância entre dois pontos guardados, em células.
const MIN_SPACING: f32 = 0.05;

/// O caminho de um arraste de pincel ou de borracha.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::brush_stroke::StrokeTrail;
/// use daidalos_core::document::{BrushWidth, Softness};
/// use daidalos_core::geometry::WorldPoint;
///
/// let start = WorldPoint::new(0.0, 0.0)?;
/// let mut trail = StrokeTrail::start(start, BrushWidth::DEFAULT, Softness::DEFAULT);
/// trail.extend(WorldPoint::new(0.1, 0.0)?);
/// assert_eq!(trail.path().points(), [start]);
/// # Ok::<(), daidalos_core::geometry::WorldError>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct StrokeTrail {
    points: Vec<WorldPoint>,
    width: BrushWidth,
    softness: Softness,
}

impl StrokeTrail {
    /// O botão desceu em `at`.
    #[must_use]
    pub fn start(at: WorldPoint, width: BrushWidth, softness: Softness) -> Self {
        Self {
            points: vec![at],
            width,
            softness,
        }
    }

    /// O cursor passou por `at`; só entra a `max(largura / 8, 0.05)` ou mais do
    /// último ponto guardado.
    pub fn extend(&mut self, at: WorldPoint) {
        let spacing = (self.width.get() / 8.0).max(MIN_SPACING);
        let far = self
            .points
            .last()
            .is_none_or(|last| (at.x() - last.x()).hypot(at.y() - last.y()) >= spacing);
        if far {
            self.points.push(at);
        }
    }

    /// O traço até aqui.
    ///
    /// # Panics
    ///
    /// Nunca: o arraste começa com um ponto e só ganha outros.
    #[must_use]
    #[expect(
        clippy::expect_used,
        reason = "o arraste começa com um ponto e só ganha outros"
    )]
    pub fn path(&self) -> BrushPath {
        BrushPath::new(self.points.clone(), self.width, self.softness)
            .expect("a trail starts with one point")
    }
}

/// Um traço de pincel em andamento.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::brush_stroke::BrushStroke;
/// use daidalos_app::editor::paint_settings::PaintSettings;
/// use daidalos_core::commands::EditCommand;
/// use daidalos_core::document::{LayerId, ShapeId};
/// use daidalos_core::geometry::WorldPoint;
/// use uuid::Uuid;
///
/// let id = ShapeId::from_uuid(Uuid::from_u128(1));
/// let at = WorldPoint::new(2.0, 2.0)?;
/// let click = BrushStroke::start(id, &PaintSettings::default(), at);
/// assert!(matches!(click.finish(LayerId::FIRST), EditCommand::AddShape { .. }));
/// # Ok::<(), daidalos_core::geometry::WorldError>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct BrushStroke {
    id: ShapeId,
    paint: Paint,
    trail: StrokeTrail,
}

impl BrushStroke {
    /// O botão desceu em `at`: o item já nasce com `id` e os valores da barra.
    #[must_use]
    pub fn start(id: ShapeId, settings: &PaintSettings, at: WorldPoint) -> Self {
        Self {
            id,
            paint: settings.paint.clone(),
            trail: StrokeTrail::start(at, settings.width, settings.softness),
        }
    }

    /// O cursor passou por `at`.
    pub fn extend(&mut self, at: WorldPoint) {
        self.trail.extend(at);
    }

    /// O item como ficaria se o botão subisse agora; um ponto só é a bolinha.
    #[must_use]
    pub fn item(&self) -> AreaFill {
        let geometry = FloorGeometry::Brush(self.trail.path());
        AreaFill::new(self.id, geometry, Some(self.paint.clone()), None)
    }

    /// O botão subiu: o traço entra no topo da camada, num passo de undo.
    #[must_use]
    pub fn finish(self, layer: LayerId) -> EditCommand {
        EditCommand::AddShape {
            layer,
            shape: self.item(),
        }
    }
}

#[cfg(test)]
mod tests {
    use daidalos_core::document::{Color, DocumentName, MapDocument};
    use uuid::Uuid;

    use super::*;

    fn point(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).expect("finite")
    }

    fn settings(width: f32, softness: f32) -> PaintSettings {
        PaintSettings {
            paint: Paint::Solid(Color::rgb(1, 2, 3)),
            width: BrushWidth::new(width).expect("in range"),
            softness: Softness::new(softness).expect("in range"),
            ..PaintSettings::default()
        }
    }

    fn points_after(width: f32, path: &[(f32, f32)]) -> Vec<WorldPoint> {
        let first = point(path[0].0, path[0].1);
        let width = BrushWidth::new(width).expect("in range");
        let mut trail = StrokeTrail::start(first, width, Softness::DEFAULT);
        for &(x, y) in &path[1..] {
            trail.extend(point(x, y));
        }
        trail.path().points().to_vec()
    }

    fn stroke(settings: &PaintSettings) -> BrushStroke {
        let id = ShapeId::from_uuid(Uuid::from_u128(1));
        BrushStroke::start(id, settings, point(0.0, 0.0))
    }

    #[test]
    fn points_closer_than_an_eighth_of_the_width_are_dropped() {
        let kept = points_after(2.0, &[(0.0, 0.0), (0.2, 0.0), (0.25, 0.0), (0.4, 0.0)]);
        assert_eq!(kept, [point(0.0, 0.0), point(0.25, 0.0)]);
    }

    #[test]
    fn thin_brush_keeps_points_a_twentieth_of_a_cell_apart() {
        let kept = points_after(0.25, &[(0.0, 0.0), (0.04, 0.0), (0.06, 0.0)]);
        assert_eq!(kept, [point(0.0, 0.0), point(0.06, 0.0)]);
    }

    #[test]
    fn the_item_carries_the_paint_the_width_and_the_softness() {
        let mut dragged = stroke(&settings(1.0, 0.5));
        dragged.extend(point(3.0, 0.0));
        let item = dragged.item();
        assert_eq!(item.fill(), Some(&Paint::Solid(Color::rgb(1, 2, 3))));
        assert_eq!(item.stroke(), None);
        let path = match item.geometry() {
            FloorGeometry::Brush(path) => Some(path),
            _ => None,
        }
        .expect("a brush item");
        assert_eq!(path.points(), [point(0.0, 0.0), point(3.0, 0.0)]);
        assert_eq!((path.width().get(), path.softness().get()), (1.0, 0.5));
    }

    #[test]
    fn click_without_drag_adds_a_dab_that_one_undo_removes() {
        let mut document = MapDocument::new(DocumentName::new("Cripta").expect("valid"));
        let before = document.clone();
        let click = stroke(&settings(2.0, 0.0));
        let item = click.item();
        assert_eq!(item.bounds().width(), 2.0);
        let command = click.finish(LayerId::FIRST);
        assert_eq!(
            command,
            EditCommand::AddShape {
                layer: LayerId::FIRST,
                shape: item
            }
        );
        let inverse = command.apply(&mut document).expect("floor layer");
        assert_ne!(document, before);
        inverse.apply(&mut document).expect("undo");
        assert_eq!(document, before);
    }
}
