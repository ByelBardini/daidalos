//! O traço de retângulo e elipse por arraste, sem UI: o ponto onde o botão
//! desceu, o ponto atual e o Shift (quadrado/círculo). Também o ponto de
//! desenho sob o cursor (com ou sem snap); a conversão tela → mundo é da
//! [`Camera`].

use daidalos_core::geometry::{ShapeGeometry, WorldPoint, WorldRect, snap_to_grid};

use crate::editor::camera::{Camera, CameraError, ScreenPoint};

/// As formas traçadas por arraste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragShapeKind {
    /// A caixa do arraste.
    Rectangle,
    /// A elipse inscrita na caixa do arraste.
    Ellipse,
}

/// Um retângulo ou elipse sendo traçado: o canto fixo e o canto que segue o
/// cursor (já quadrado com o Shift).
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::shape_drawing::{DragShapeDraft, DragShapeKind};
/// use daidalos_core::geometry::{ShapeView, WorldPoint};
///
/// let mut draft = DragShapeDraft::start(DragShapeKind::Rectangle, WorldPoint::new(2.0, 1.0)?);
/// draft.update(WorldPoint::new(5.0, 3.0)?, false);
/// let room = draft.finish().expect("the drag has area");
/// assert!(matches!(room.view(), ShapeView::Rect(_)));
/// # Ok::<(), daidalos_core::geometry::WorldError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DragShapeDraft {
    kind: DragShapeKind,
    anchor: WorldPoint,
    corner: WorldPoint,
}

impl DragShapeDraft {
    /// O botão desceu em `point`: a caixa ainda não tem área.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::shape_drawing::{DragShapeDraft, DragShapeKind};
    /// use daidalos_core::geometry::WorldPoint;
    ///
    /// let draft = DragShapeDraft::start(DragShapeKind::Ellipse, WorldPoint::new(1.0, 1.0)?);
    /// assert_eq!(draft.preview(), None);
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    #[must_use]
    pub const fn start(kind: DragShapeKind, point: WorldPoint) -> Self {
        Self {
            kind,
            anchor: point,
            corner: point,
        }
    }

    /// O cursor foi a `point`. Com `square` (Shift), o lado é o maior dos
    /// dois, no sentido do arraste.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::shape_drawing::{DragShapeDraft, DragShapeKind};
    /// use daidalos_core::geometry::{WorldPoint, WorldRect};
    ///
    /// let mut draft = DragShapeDraft::start(DragShapeKind::Rectangle, WorldPoint::new(0.0, 0.0)?);
    /// draft.update(WorldPoint::new(3.0, 1.0)?, true);
    /// let square = draft.preview().expect("has area").bounds();
    /// assert_eq!(square.max(), WorldPoint::new(3.0, 3.0)?);
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    pub fn update(&mut self, point: WorldPoint, square: bool) {
        self.corner = if square {
            squared_corner(self.anchor, point)
        } else {
            point
        };
    }

    /// A forma até aqui; caixa sem área → `None`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::shape_drawing::{DragShapeDraft, DragShapeKind};
    /// use daidalos_core::geometry::{ShapeView, WorldPoint};
    ///
    /// let mut draft = DragShapeDraft::start(DragShapeKind::Ellipse, WorldPoint::new(1.0, 1.0)?);
    /// draft.update(WorldPoint::new(4.0, 3.0)?, false);
    /// let well = draft.preview().expect("has area");
    /// assert!(matches!(well.view(), ShapeView::Ellipse { rx: 1.5, ry: 1.0, .. }));
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    #[must_use]
    pub fn preview(&self) -> Option<ShapeGeometry> {
        let bounds = WorldRect::from_corners(self.anchor, self.corner);
        let shape = match self.kind {
            DragShapeKind::Rectangle => ShapeGeometry::rect(bounds),
            DragShapeKind::Ellipse => {
                ShapeGeometry::ellipse(bounds.center(), bounds.width() / 2.0, bounds.height() / 2.0)
            }
        };
        shape.ok()
    }

    /// O botão subiu: a forma final; sem área (um clique sem arrastar) →
    /// `None`, e nenhum comando nasce.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::shape_drawing::{DragShapeDraft, DragShapeKind};
    /// use daidalos_core::geometry::WorldPoint;
    ///
    /// let click = DragShapeDraft::start(DragShapeKind::Rectangle, WorldPoint::new(2.0, 2.0)?);
    /// assert_eq!(click.finish(), None);
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    #[must_use]
    pub fn finish(self) -> Option<ShapeGeometry> {
        self.preview()
    }
}

/// O canto oposto de um quadrado com o lado maior do arraste, no sentido dele.
fn squared_corner(anchor: WorldPoint, point: WorldPoint) -> WorldPoint {
    let (dx, dy) = (point.x() - anchor.x(), point.y() - anchor.y());
    let side = dx.abs().max(dy.abs());
    anchor
        .offset(side.copysign(dx), side.copysign(dy))
        .unwrap_or(point)
}

/// O snap que vale agora: o interruptor do rodapé, invertido com o Alt
/// segurado.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::shape_drawing::effective_snap;
///
/// assert!(effective_snap(true, false));
/// assert!(!effective_snap(true, true));
/// assert!(effective_snap(false, true));
/// ```
#[must_use]
pub const fn effective_snap(switch_on: bool, alt_held: bool) -> bool {
    switch_on != alt_held
}

/// O ponto do mundo sob `at`; com `snap`, no múltiplo de 0,5 célula mais
/// próximo.
///
/// # Errors
///
/// [`CameraError::World`] quando o ponto sai do mundo representável.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::camera::{Camera, ScreenPoint};
/// use daidalos_app::editor::shape_drawing::drawing_point;
/// use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
///
/// let camera = Camera::new(WorldPoint::new(0.0, 0.0)?, PixelsPerCell::DEFAULT);
/// let at = ScreenPoint::new(88.0, 52.0)?;
/// assert_eq!(drawing_point(camera, at, true)?, WorldPoint::new(1.5, 0.5)?);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn drawing_point(
    camera: Camera,
    at: ScreenPoint,
    snap: bool,
) -> Result<WorldPoint, CameraError> {
    let point = camera.screen_to_world(at)?;
    if !snap {
        return Ok(point);
    }
    Ok(snap_to_grid(point)?)
}

#[cfg(test)]
mod tests {
    use daidalos_core::geometry::{PixelsPerCell, ShapeView};

    use super::*;

    fn point(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).expect("finite")
    }

    fn dragged(
        kind: DragShapeKind,
        from: (f32, f32),
        to: (f32, f32),
        square: bool,
    ) -> Option<ShapeGeometry> {
        let mut draft = DragShapeDraft::start(kind, point(from.0, from.1));
        draft.update(point(to.0, to.1), square);
        draft.finish()
    }

    fn rect_of(shape: Option<ShapeGeometry>) -> WorldRect {
        let shape = shape.expect("the drag has area");
        let bounds = match shape.view() {
            ShapeView::Rect(bounds) => Some(bounds),
            ShapeView::Ellipse { .. } | ShapeView::Polygon(_) => None,
        };
        bounds.expect("the drag is a rectangle")
    }

    fn corners(min: (f32, f32), max: (f32, f32)) -> WorldRect {
        WorldRect::from_corners(point(min.0, min.1), point(max.0, max.1))
    }

    #[test]
    fn drag_becomes_the_box_in_either_direction() {
        let down_right = dragged(DragShapeKind::Rectangle, (2.0, 1.0), (5.0, 3.0), false);
        let up_left = dragged(DragShapeKind::Rectangle, (5.0, 3.0), (2.0, 1.0), false);
        assert_eq!(rect_of(down_right), corners((2.0, 1.0), (5.0, 3.0)));
        assert_eq!(rect_of(up_left), corners((2.0, 1.0), (5.0, 3.0)));
    }

    #[test]
    fn shift_makes_a_square_with_the_longer_side_along_the_drag() {
        let right = dragged(DragShapeKind::Rectangle, (0.0, 0.0), (3.0, 1.0), true);
        let left = dragged(DragShapeKind::Rectangle, (0.0, 0.0), (-3.0, 1.0), true);
        assert_eq!(rect_of(right), corners((0.0, 0.0), (3.0, 3.0)));
        assert_eq!(rect_of(left), corners((-3.0, 0.0), (0.0, 3.0)));
    }

    #[test]
    fn ellipse_fills_the_drag_box() {
        let well = dragged(DragShapeKind::Ellipse, (1.0, 1.0), (4.0, 3.0), false).expect("area");
        assert_eq!(
            well.view(),
            ShapeView::Ellipse {
                center: point(2.5, 2.0),
                rx: 1.5,
                ry: 1.0
            }
        );
    }

    #[test]
    fn shift_ellipse_is_a_circle() {
        let circle = dragged(DragShapeKind::Ellipse, (0.0, 0.0), (2.0, -1.0), true).expect("area");
        assert!(
            matches!(
                circle.view(),
                ShapeView::Ellipse {
                    rx: 1.0,
                    ry: 1.0,
                    ..
                }
            ),
            "{circle:?}"
        );
    }

    #[test]
    fn press_and_release_on_the_same_point_draws_nothing() {
        assert_eq!(
            dragged(DragShapeKind::Rectangle, (2.0, 2.0), (2.0, 2.0), false),
            None
        );
        assert_eq!(
            dragged(DragShapeKind::Ellipse, (2.0, 2.0), (2.0, 2.0), true),
            None
        );
    }

    #[test]
    fn flat_drag_draws_nothing() {
        assert_eq!(
            dragged(DragShapeKind::Rectangle, (1.0, 1.0), (4.0, 1.0), false),
            None
        );
    }

    #[test]
    fn alt_inverts_the_snap_switch() {
        assert!(effective_snap(true, false));
        assert!(!effective_snap(true, true));
        assert!(effective_snap(false, true));
        assert!(!effective_snap(false, false));
    }

    #[test]
    fn drawing_point_snaps_only_when_asked() -> Result<(), CameraError> {
        let camera = Camera::new(point(-1.0, -1.0), PixelsPerCell::DEFAULT);
        let at = ScreenPoint::new(160.0, 100.0)?;
        assert_eq!(drawing_point(camera, at, true)?, point(1.5, 0.5));
        let raw = drawing_point(camera, at, false)?;
        assert!(
            (raw.x() - 1.285_714).abs() < 1e-4 && (raw.y() - 0.428_571).abs() < 1e-4,
            "{raw:?}"
        );
        Ok(())
    }
}
