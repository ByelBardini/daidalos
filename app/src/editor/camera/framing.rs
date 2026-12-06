//! Enquadramentos da câmera: caber uma caixa, centrar num ponto e o zoom no
//! centro do viewport (teclado e botões do rodapé).

use daidalos_core::geometry::{PixelsPerCell, WorldPoint, WorldRect};

use super::{Camera, CameraError, ScreenPoint, ViewportSize};

impl Camera {
    /// O maior zoom (travado em `10..=400` px por célula) em que `bounds`
    /// cabe no viewport deixando `margin_px` de cada lado, com o centro da
    /// caixa no centro da tela. Caixa sem largura nem altura (um ponto):
    /// mantém o zoom atual e só centra.
    ///
    /// # Errors
    ///
    /// [`CameraError::World`] quando a nova origem estoura `f32`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::{Camera, ViewportSize};
    /// use daidalos_core::geometry::{PixelsPerCell, WorldPoint, WorldRect};
    ///
    /// let camera = Camera::new(WorldPoint::new(0.0, 0.0)?, PixelsPerCell::DEFAULT);
    /// let room = WorldRect::from_corners(WorldPoint::new(0.0, 0.0)?, WorldPoint::new(10.0, 5.0)?);
    /// let framed = camera.fit(room, ViewportSize::new(1_000.0, 1_000.0)?, 0.0)?;
    /// assert_eq!(framed.zoom().get(), 100.0);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn fit(
        self,
        bounds: WorldRect,
        size: ViewportSize,
        margin_px: f32,
    ) -> Result<Self, CameraError> {
        let zoom = fitting_zoom(bounds, size, margin_px).unwrap_or(self.zoom);
        Self::new(self.origin, zoom).centered_on(bounds.center(), size)
    }

    /// Mantém o zoom e põe `point` no centro do viewport.
    ///
    /// # Errors
    ///
    /// [`CameraError::World`] quando a nova origem estoura `f32`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::{Camera, ViewportSize};
    /// use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
    ///
    /// let camera = Camera::new(WorldPoint::new(9.0, 9.0)?, PixelsPerCell::DEFAULT);
    /// let centered = camera.centered_on(WorldPoint::new(0.0, 0.0)?, ViewportSize::new(140.0, 70.0)?)?;
    /// assert_eq!(centered.origin(), WorldPoint::new(-1.0, -0.5)?);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn centered_on(self, point: WorldPoint, size: ViewportSize) -> Result<Self, CameraError> {
        let scale = self.zoom.get();
        let origin = WorldPoint::new(
            point.x() - size.width / 2.0 / scale,
            point.y() - size.height / 2.0 / scale,
        )?;
        Ok(Self::new(origin, self.zoom))
    }

    /// O [`Camera::zoom_at`] com o centro do viewport como âncora: o ponto do
    /// mundo no centro continua no centro. Com erro, a câmera fica como estava.
    ///
    /// # Errors
    ///
    /// Os mesmos do [`Camera::zoom_at`].
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::{Camera, ViewportSize};
    /// use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
    ///
    /// let mut camera = Camera::new(WorldPoint::new(0.0, 0.0)?, PixelsPerCell::DEFAULT);
    /// camera.zoom_at_center(ViewportSize::new(140.0, 140.0)?, 2.0)?;
    /// assert_eq!(camera.origin(), WorldPoint::new(0.5, 0.5)?);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn zoom_at_center(&mut self, size: ViewportSize, factor: f32) -> Result<(), CameraError> {
        let center = ScreenPoint::new(size.width / 2.0, size.height / 2.0)?;
        self.zoom_at(center, factor)
    }
}

/// O zoom em que a caixa cabe na área útil; `None` com a caixa num ponto.
/// Lado de tamanho 0 não limita (uma linha cabe em qualquer zoom naquele eixo).
fn fitting_zoom(bounds: WorldRect, size: ViewportSize, margin_px: f32) -> Option<PixelsPerCell> {
    let fit_side = |available: f32, extent: f32| {
        (extent > 0.0).then(|| (available - 2.0 * margin_px).max(0.0) / extent)
    };
    let along_x = fit_side(size.width, bounds.width());
    let along_y = fit_side(size.height, bounds.height());
    let zoom = match (along_x, along_y) {
        (Some(x), Some(y)) => x.min(y),
        (Some(single), None) | (None, Some(single)) => single,
        (None, None) => return None,
    };
    Some(PixelsPerCell::clamped(zoom))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).expect("test coordinates are finite")
    }

    fn rect(min: (f32, f32), max: (f32, f32)) -> WorldRect {
        WorldRect::from_corners(world(min.0, min.1), world(max.0, max.1))
    }

    fn editor_viewport() -> ViewportSize {
        ViewportSize::new(956.0, 718.0).expect("the editor viewport is valid")
    }

    fn default_camera() -> Camera {
        Camera::new(world(0.0, 0.0), PixelsPerCell::DEFAULT)
    }

    fn on_screen(camera: Camera, x: f32, y: f32) -> (f32, f32) {
        let point = camera.world_to_screen(world(x, y)).expect("fits in f32");
        (point.x(), point.y())
    }

    fn assert_close(actual: (f32, f32), expected: (f32, f32)) {
        let gap = ((actual.0 - expected.0).abs(), (actual.1 - expected.1).abs());
        assert!(
            gap.0 <= 0.01 && gap.1 <= 0.01,
            "expected {expected:?}, got {actual:?}"
        );
    }

    #[test]
    fn fit_shows_the_whole_box_inside_the_margin() {
        let framed = default_camera()
            .fit(rect((1.0, 1.0), (9.0, 7.0)), editor_viewport(), 48.0)
            .expect("the box fits");
        let (left, top) = on_screen(framed, 1.0, 1.0);
        let (right, bottom) = on_screen(framed, 9.0, 7.0);
        assert!(left >= 47.99 && top >= 47.99, "({left}, {top})");
        assert!(right <= 908.01 && bottom <= 670.01, "({right}, {bottom})");
        assert!(
            (bottom - top - 622.0).abs() < 0.01,
            "the tighter side fills its room"
        );
    }

    #[test]
    fn fit_puts_the_box_center_at_the_screen_center() {
        let framed = default_camera()
            .fit(rect((1.0, 1.0), (9.0, 7.0)), editor_viewport(), 48.0)
            .expect("the box fits");
        assert_close(on_screen(framed, 5.0, 4.0), (478.0, 359.0));
    }

    #[test]
    fn fit_of_a_huge_box_stops_at_the_minimum_zoom() {
        let framed = default_camera()
            .fit(
                rect((0.0, 0.0), (10_000.0, 10_000.0)),
                editor_viewport(),
                48.0,
            )
            .expect("the box center fits");
        assert_eq!(framed.zoom(), PixelsPerCell::MIN);
    }

    #[test]
    fn fit_of_a_tiny_box_stops_at_the_maximum_zoom() {
        let framed = default_camera()
            .fit(rect((0.0, 0.0), (0.1, 0.1)), editor_viewport(), 48.0)
            .expect("the box fits");
        assert_eq!(framed.zoom(), PixelsPerCell::MAX);
    }

    #[test]
    fn fit_of_a_point_keeps_the_zoom_and_centers_it() {
        let zoomed = Camera::new(world(0.0, 0.0), PixelsPerCell::MAX);
        let framed = zoomed
            .fit(rect((3.0, 2.0), (3.0, 2.0)), editor_viewport(), 48.0)
            .expect("the point fits");
        assert_eq!(framed.zoom(), PixelsPerCell::MAX);
        assert_close(on_screen(framed, 3.0, 2.0), (478.0, 359.0));
    }

    #[test]
    fn fit_of_a_flat_line_uses_only_its_long_side() {
        let framed = default_camera()
            .fit(rect((0.0, 0.0), (8.6, 0.0)), editor_viewport(), 48.0)
            .expect("the line fits");
        assert!((framed.zoom().get() - 860.0 / 8.6).abs() < 0.01);
    }

    #[test]
    fn centered_on_the_origin_keeps_the_zoom() {
        let centered = default_camera()
            .centered_on(world(0.0, 0.0), editor_viewport())
            .expect("the origin fits");
        let origin = centered.origin();
        assert_close((origin.x(), origin.y()), (-6.83, -5.13));
        assert_eq!(centered.zoom(), PixelsPerCell::DEFAULT);
    }

    #[test]
    fn zoom_at_center_keeps_the_center_point_in_place() {
        let mut camera = Camera::new(world(-3.0, 2.0), PixelsPerCell::DEFAULT);
        let center = ScreenPoint::new(478.0, 359.0).expect("finite");
        let before = camera.screen_to_world(center).expect("fits");
        camera
            .zoom_at_center(editor_viewport(), 1.25)
            .expect("1.25 is a valid factor");
        assert!((camera.zoom().get() - 87.5).abs() < 1e-4);
        assert_close(on_screen(camera, before.x(), before.y()), (478.0, 359.0));
    }

    #[test]
    fn zoom_at_center_refuses_a_zero_factor() {
        let mut camera = default_camera();
        let refused = camera.zoom_at_center(editor_viewport(), 0.0);
        assert_eq!(refused, Err(CameraError::InvalidZoomFactor { factor: 0.0 }));
        assert_eq!(camera, default_camera());
    }
}
