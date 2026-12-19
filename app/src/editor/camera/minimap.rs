//! A conta do minimapa: o retângulo do mundo que a vista mostra e o quadro
//! mundo ↔ minimapa.
//!
//! O quadro tem a própria escala, sem a faixa do zoom da câmera: um mapa de
//! 1000 células fica abaixo dos 10 px por célula.

use daidalos_core::geometry::{WorldPoint, WorldRect};

use super::{Camera, ScreenPoint, ViewportSize};

impl Camera {
    /// O retângulo do mundo que um viewport do tamanho dado mostra. Canto que
    /// estoura `f32` cai na origem da câmera.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::{Camera, ViewportSize};
    /// use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
    ///
    /// let camera = Camera::new(WorldPoint::new(0.0, 0.0)?, PixelsPerCell::DEFAULT);
    /// let view = camera.visible_rect(ViewportSize::new(140.0, 70.0)?);
    /// assert_eq!(view.max(), WorldPoint::new(2.0, 1.0)?);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn visible_rect(self, size: ViewportSize) -> WorldRect {
        let bottom_right = ScreenPoint {
            x: size.width,
            y: size.height,
        };
        let far = self.screen_to_world(bottom_right).unwrap_or(self.origin);
        WorldRect::from_corners(self.origin, far)
    }
}

/// O enquadramento do minimapa: o conteúdo e a vista, centrados no tamanho do
/// minimapa como o `preserveAspectRatio="xMidYMid meet"` do SVG.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::camera::{MinimapFrame, ScreenPoint, ViewportSize};
/// use daidalos_core::geometry::{WorldPoint, WorldRect};
///
/// let view = WorldRect::from_corners(WorldPoint::new(0.0, 0.0)?, WorldPoint::new(40.0, 30.0)?);
/// let frame = MinimapFrame::new(None, view, ViewportSize::new(200.0, 150.0)?);
/// assert_eq!(frame.world_at(ScreenPoint::new(100.0, 75.0)?), WorldPoint::new(20.0, 15.0)?);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MinimapFrame {
    bounds: WorldRect,
    size: ViewportSize,
}

impl MinimapFrame {
    /// Enquadra a união de `content` e `view`; sem conteúdo, só a vista.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::{MinimapFrame, ViewportSize};
    /// use daidalos_core::geometry::{WorldPoint, WorldRect};
    ///
    /// let view = WorldRect::from_corners(WorldPoint::new(0.0, 0.0)?, WorldPoint::new(4.0, 3.0)?);
    /// let frame = MinimapFrame::new(None, view, ViewportSize::new(200.0, 150.0)?);
    /// assert_eq!(frame.view_box(), view);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn new(content: Option<WorldRect>, view: WorldRect, size: ViewportSize) -> Self {
        let bounds = content.map_or(view, |content| content.union(view));
        Self { bounds, size }
    }

    /// O retângulo do mundo para o `viewBox` do SVG (o SVG faz a centragem).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::{MinimapFrame, ViewportSize};
    /// use daidalos_core::geometry::{WorldPoint, WorldRect};
    ///
    /// let map = WorldRect::from_corners(WorldPoint::new(-2.0, 0.0)?, WorldPoint::new(8.0, 5.0)?);
    /// let view = WorldRect::from_corners(WorldPoint::new(0.0, 0.0)?, WorldPoint::new(4.0, 3.0)?);
    /// let frame = MinimapFrame::new(Some(map), view, ViewportSize::new(200.0, 150.0)?);
    /// assert_eq!(frame.view_box(), map);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn view_box(self) -> WorldRect {
        self.bounds
    }

    /// O ponto do mundo sob um pixel do minimapa, a partir do canto superior
    /// esquerdo dele. Quadro ou minimapa sem área: o centro do quadro.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::{MinimapFrame, ScreenPoint, ViewportSize};
    /// use daidalos_core::geometry::{WorldPoint, WorldRect};
    ///
    /// let view = WorldRect::from_corners(WorldPoint::new(0.0, 0.0)?, WorldPoint::new(10.0, 10.0)?);
    /// let frame = MinimapFrame::new(None, view, ViewportSize::new(200.0, 100.0)?);
    /// // Sobram 50 px de cada lado; o quadro começa no pixel 50.
    /// assert_eq!(frame.world_at(ScreenPoint::new(50.0, 0.0)?), WorldPoint::new(0.0, 0.0)?);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn world_at(self, point: ScreenPoint) -> WorldPoint {
        let center = self.bounds.center();
        let Some(scale) = self.pixels_per_cell() else {
            return center;
        };
        let x = center.x() + (point.x - self.size.width / 2.0) / scale;
        let y = center.y() + (point.y - self.size.height / 2.0) / scale;
        WorldPoint::new(x, y).unwrap_or(center)
    }

    /// A escala em que o quadro cabe no minimapa. Lado sem extensão não
    /// limita; `None` sem escala utilizável (quadro num ponto, minimapa zero).
    fn pixels_per_cell(self) -> Option<f32> {
        let along_x = self.size.width / self.bounds.width();
        let along_y = self.size.height / self.bounds.height();
        [along_x, along_y]
            .into_iter()
            .filter(|scale| scale.is_finite() && *scale > 0.0)
            .reduce(f32::min)
    }
}

#[cfg(test)]
mod tests {
    use daidalos_core::geometry::PixelsPerCell;

    use super::*;

    fn world(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).expect("test coordinates are finite")
    }

    fn rect(min: (f32, f32), max: (f32, f32)) -> WorldRect {
        WorldRect::from_corners(world(min.0, min.1), world(max.0, max.1))
    }

    fn size(width: f32, height: f32) -> ViewportSize {
        ViewportSize::new(width, height).expect("test sizes are valid")
    }

    fn assert_world_at(frame: MinimapFrame, pixel: (f32, f32), expected: (f32, f32)) {
        let point = ScreenPoint::new(pixel.0, pixel.1).expect("test pixels are finite");
        let actual = frame.world_at(point);
        assert!(
            (actual.x() - expected.0).abs() < 0.01 && (actual.y() - expected.1).abs() < 0.01,
            "pixel {pixel:?}: expected {expected:?}, got {actual:?}"
        );
    }

    #[test]
    fn visible_rect_spans_the_viewport_at_the_camera_zoom() {
        let camera = Camera::new(world(-3.0, 2.0), PixelsPerCell::DEFAULT);
        let view = camera.visible_rect(size(700.0, 350.0));
        assert_eq!(view, rect((-3.0, 2.0), (7.0, 7.0)));
    }

    #[test]
    fn visible_rect_past_the_float_limit_collapses_on_the_origin() {
        let far = world(f32::MAX, f32::MAX);
        let camera = Camera::new(far, PixelsPerCell::MIN);
        let view = camera.visible_rect(size(f32::MAX, f32::MAX));
        assert_eq!(view, WorldRect::from_corners(far, far));
    }

    #[test]
    fn frame_without_content_is_the_view() {
        let view = rect((1.0, 1.0), (5.0, 4.0));
        let frame = MinimapFrame::new(None, view, size(200.0, 150.0));
        assert_eq!(frame.view_box(), view);
    }

    #[test]
    fn view_inside_the_content_does_not_change_the_frame() {
        let content = rect((0.0, 0.0), (40.0, 30.0));
        let view = rect((10.0, 10.0), (20.0, 15.0));
        let frame = MinimapFrame::new(Some(content), view, size(200.0, 150.0));
        assert_eq!(frame.view_box(), content);
    }

    #[test]
    fn far_view_expands_the_frame_to_reach_it() {
        let content = rect((0.0, 0.0), (10.0, 10.0));
        let view = rect((90.0, -20.0), (100.0, -10.0));
        let frame = MinimapFrame::new(Some(content), view, size(200.0, 150.0));
        assert_eq!(frame.view_box(), rect((0.0, -20.0), (100.0, 10.0)));
    }

    #[test]
    fn click_at_the_middle_gives_the_center_of_the_union() {
        let content = rect((0.0, 0.0), (10.0, 10.0));
        let view = rect((20.0, 0.0), (40.0, 30.0));
        let frame = MinimapFrame::new(Some(content), view, size(200.0, 150.0));
        assert_world_at(frame, (100.0, 75.0), (20.0, 15.0));
    }

    #[test]
    fn side_bands_of_a_tall_frame_map_outside_the_box() {
        let view = rect((0.0, 0.0), (10.0, 10.0));
        let frame = MinimapFrame::new(None, view, size(200.0, 100.0));
        assert_world_at(frame, (50.0, 0.0), (0.0, 0.0));
        assert_world_at(frame, (150.0, 100.0), (10.0, 10.0));
        assert_world_at(frame, (0.0, 50.0), (-5.0, 5.0));
    }

    #[test]
    fn top_bands_of_a_wide_frame_map_outside_the_box() {
        let view = rect((0.0, 0.0), (40.0, 10.0));
        let frame = MinimapFrame::new(None, view, size(200.0, 150.0));
        assert_world_at(frame, (0.0, 50.0), (0.0, 0.0));
        assert_world_at(frame, (0.0, 0.0), (0.0, -10.0));
    }

    #[test]
    fn thousand_cell_map_converts_below_the_camera_zoom_range() {
        let content = rect((0.0, 0.0), (1000.0, 750.0));
        let view = rect((0.0, 0.0), (10.0, 10.0));
        let frame = MinimapFrame::new(Some(content), view, size(200.0, 150.0));
        assert_world_at(frame, (200.0, 150.0), (1000.0, 750.0));
        assert_world_at(frame, (20.0, 30.0), (100.0, 150.0));
    }

    #[test]
    fn negative_coordinates_convert_from_the_frame_corner() {
        let view = rect((-30.0, -20.0), (-10.0, -5.0));
        let frame = MinimapFrame::new(None, view, size(200.0, 150.0));
        assert_world_at(frame, (0.0, 0.0), (-30.0, -20.0));
        assert_world_at(frame, (50.0, 30.0), (-25.0, -17.0));
    }

    #[test]
    fn empty_view_without_content_answers_its_own_point() {
        let view = rect((3.0, 4.0), (3.0, 4.0));
        let frame = MinimapFrame::new(None, view, size(200.0, 150.0));
        assert_world_at(frame, (10.0, 10.0), (3.0, 4.0));
    }

    #[test]
    fn flat_frame_uses_only_its_long_side() {
        let view = rect((0.0, 2.0), (20.0, 2.0));
        let frame = MinimapFrame::new(None, view, size(200.0, 150.0));
        assert_world_at(frame, (50.0, 75.0), (5.0, 2.0));
    }

    #[test]
    fn minimap_without_area_answers_the_frame_center() {
        let view = rect((0.0, 0.0), (10.0, 6.0));
        let frame = MinimapFrame::new(None, view, size(0.0, 0.0));
        assert_world_at(frame, (10.0, 10.0), (5.0, 3.0));
    }
}
