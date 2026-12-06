//! A navegação pelo teclado e pelos botões do rodapé: setas andam a vista,
//! Ctrl+=/Ctrl+− aproximam e afastam no centro, Shift+1 enquadra tudo e
//! Shift+0 vai para a origem. O que a tecla pede e o que isso faz na câmera.

use daidalos_core::geometry::{WorldPoint, WorldRect};
use dioxus::html::Code;
use dioxus::prelude::{Key, Modifiers};

use crate::editor::camera::{Camera, CameraError, ScreenDelta, ViewportSize};

/// Pixels que uma seta anda a vista.
const ARROW_STEP_PX: f32 = 80.0;

/// Com Shift, a seta anda cinco passos.
const ARROW_STEP_SHIFTED_PX: f32 = 400.0;

/// Fator do zoom do teclado e dos botões −/+ do rodapé.
pub const STEP_ZOOM_FACTOR: f32 = 1.25;

/// Margem em pixels em volta do conteúdo no "Enquadrar tudo".
pub const FIT_MARGIN_PX: f32 = 48.0;

/// Um pedido de navegação, do teclado ou dos botões do rodapé.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::navigation_keys::NavigationAction;
///
/// assert_ne!(NavigationAction::ZoomIn, NavigationAction::ZoomOut);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NavigationAction {
    /// Arrasta a vista como o pan do mouse (o conteúdo anda `delta`).
    Pan(ScreenDelta),
    /// Aproxima ×1,25 no centro do viewport.
    ZoomIn,
    /// Afasta ÷1,25 no centro do viewport.
    ZoomOut,
    /// Enquadra as formas das camadas visíveis; sem forma, vai para a origem.
    FitAll,
    /// Põe a origem do mundo no centro, sem mudar o zoom.
    GoToOrigin,
}

impl NavigationAction {
    /// A câmera depois da ação, num viewport de `size`, com `content` a caixa
    /// das formas visíveis (`None` sem forma).
    ///
    /// # Errors
    ///
    /// [`CameraError::World`] quando a nova origem estoura `f32`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::{Camera, ViewportSize};
    /// use daidalos_app::editor::navigation_keys::NavigationAction;
    /// use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
    ///
    /// let camera = Camera::new(WorldPoint::new(5.0, 5.0)?, PixelsPerCell::DEFAULT);
    /// let size = ViewportSize::new(140.0, 140.0)?;
    /// let moved = NavigationAction::FitAll.applied_to(camera, size, None)?;
    /// assert_eq!(moved.origin(), WorldPoint::new(-1.0, -1.0)?);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn applied_to(
        self,
        mut camera: Camera,
        size: ViewportSize,
        content: Option<WorldRect>,
    ) -> Result<Camera, CameraError> {
        match self {
            Self::Pan(delta) => camera.pan_by(delta)?,
            Self::ZoomIn => camera.zoom_at_center(size, STEP_ZOOM_FACTOR)?,
            Self::ZoomOut => camera.zoom_at_center(size, STEP_ZOOM_FACTOR.recip())?,
            Self::FitAll => return fit_all(camera, size, content),
            Self::GoToOrigin => return camera.centered_on(world_origin(), size),
        }
        Ok(camera)
    }
}

fn fit_all(
    camera: Camera,
    size: ViewportSize,
    content: Option<WorldRect>,
) -> Result<Camera, CameraError> {
    match content {
        Some(bounds) => camera.fit(bounds, size, FIT_MARGIN_PX),
        None => camera.centered_on(world_origin(), size),
    }
}

fn world_origin() -> WorldPoint {
    #[expect(clippy::expect_used, reason = "(0, 0) é finito")]
    let origin = WorldPoint::new(0.0, 0.0).expect("(0, 0) is finite");
    origin
}

/// A ação de navegação de uma tecla, ou `None`. Setas sem Ctrl/Alt/Meta
/// andam 80 px no sentido em que a **vista** anda (seta para a direita
/// mostra o que está à direita), 400 px com Shift; Ctrl + `=`/`+`/`NumpadAdd`
/// aproxima, Ctrl + `-`/`NumpadSubtract` afasta; Shift + `Digit1` enquadra
/// tudo e Shift + `Digit0` vai para a origem, pelo `Code` (no ABNT2,
/// Shift+1 é "!").
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::navigation_keys::{NavigationAction, navigation_action};
/// use dioxus::html::Code;
/// use dioxus::prelude::{Key, Modifiers};
///
/// let fit = navigation_action(&Key::Character("!".to_owned()), Code::Digit1, Modifiers::SHIFT);
/// assert_eq!(fit, Some(NavigationAction::FitAll));
/// ```
#[must_use]
pub fn navigation_action(key: &Key, code: Code, modifiers: Modifiers) -> Option<NavigationAction> {
    if modifiers.intersects(Modifiers::ALT | Modifiers::META) {
        return None;
    }
    if modifiers.contains(Modifiers::CONTROL) {
        return zoom_action(key, code);
    }
    let shifted = modifiers.contains(Modifiers::SHIFT);
    arrow_pan(key, shifted).or_else(|| shifted.then(|| shifted_digit_action(code)).flatten())
}

/// Ctrl + `=`, `+` ou o + do teclado numérico aproxima; `-` ou o − numérico afasta.
fn zoom_action(key: &Key, code: Code) -> Option<NavigationAction> {
    match (key, code) {
        (_, Code::NumpadAdd) => Some(NavigationAction::ZoomIn),
        (_, Code::NumpadSubtract) => Some(NavigationAction::ZoomOut),
        (Key::Character(text), _) if text == "=" || text == "+" => Some(NavigationAction::ZoomIn),
        (Key::Character(text), _) if text == "-" => Some(NavigationAction::ZoomOut),
        _ => None,
    }
}

/// O conteúdo anda ao contrário da seta: a vista é que vai na direção dela.
fn arrow_pan(key: &Key, shifted: bool) -> Option<NavigationAction> {
    let step = if shifted {
        ARROW_STEP_SHIFTED_PX
    } else {
        ARROW_STEP_PX
    };
    let (x, y) = match key {
        Key::ArrowLeft => (step, 0.0),
        Key::ArrowRight => (-step, 0.0),
        Key::ArrowUp => (0.0, step),
        Key::ArrowDown => (0.0, -step),
        _ => return None,
    };
    ScreenDelta::new(x, y).ok().map(NavigationAction::Pan)
}

fn shifted_digit_action(code: Code) -> Option<NavigationAction> {
    match code {
        Code::Digit1 => Some(NavigationAction::FitAll),
        Code::Digit0 => Some(NavigationAction::GoToOrigin),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use daidalos_core::geometry::PixelsPerCell;

    use super::*;

    fn character(text: &str) -> Key {
        Key::Character(text.to_owned())
    }

    fn pan(x: f32, y: f32) -> NavigationAction {
        NavigationAction::Pan(ScreenDelta::new(x, y).expect("test deltas are finite"))
    }

    fn world(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).expect("test coordinates are finite")
    }

    fn square_viewport() -> ViewportSize {
        ViewportSize::new(140.0, 140.0).expect("valid viewport")
    }

    fn camera_at_origin() -> Camera {
        Camera::new(world(0.0, 0.0), PixelsPerCell::DEFAULT)
    }

    #[test]
    fn arrow_right_shows_what_is_to_the_right() {
        let action = navigation_action(&Key::ArrowRight, Code::ArrowRight, Modifiers::empty());
        assert_eq!(action, Some(pan(-80.0, 0.0)));
    }

    #[test]
    fn every_arrow_moves_eighty_pixels_its_way() {
        let no_mods = Modifiers::empty();
        assert_eq!(
            navigation_action(&Key::ArrowLeft, Code::ArrowLeft, no_mods),
            Some(pan(80.0, 0.0))
        );
        assert_eq!(
            navigation_action(&Key::ArrowUp, Code::ArrowUp, no_mods),
            Some(pan(0.0, 80.0))
        );
        assert_eq!(
            navigation_action(&Key::ArrowDown, Code::ArrowDown, no_mods),
            Some(pan(0.0, -80.0))
        );
    }

    #[test]
    fn shift_arrow_moves_five_steps() {
        let action = navigation_action(&Key::ArrowUp, Code::ArrowUp, Modifiers::SHIFT);
        assert_eq!(action, Some(pan(0.0, 400.0)));
    }

    #[test]
    fn arrow_with_control_alt_or_meta_is_not_navigation() {
        for modifiers in [Modifiers::CONTROL, Modifiers::ALT, Modifiers::META] {
            let action = navigation_action(&Key::ArrowRight, Code::ArrowRight, modifiers);
            assert_eq!(action, None, "{modifiers:?}");
        }
    }

    #[test]
    fn control_equals_or_plus_zooms_in() {
        let equals = navigation_action(&character("="), Code::Equal, Modifiers::CONTROL);
        let plus = navigation_action(
            &character("+"),
            Code::Equal,
            Modifiers::CONTROL | Modifiers::SHIFT,
        );
        let numpad = navigation_action(&character("+"), Code::NumpadAdd, Modifiers::CONTROL);
        assert_eq!(equals, Some(NavigationAction::ZoomIn));
        assert_eq!(plus, Some(NavigationAction::ZoomIn));
        assert_eq!(numpad, Some(NavigationAction::ZoomIn));
    }

    #[test]
    fn control_minus_zooms_out() {
        let minus = navigation_action(&character("-"), Code::Minus, Modifiers::CONTROL);
        let numpad = navigation_action(&character("-"), Code::NumpadSubtract, Modifiers::CONTROL);
        assert_eq!(minus, Some(NavigationAction::ZoomOut));
        assert_eq!(numpad, Some(NavigationAction::ZoomOut));
    }

    #[test]
    fn equals_without_control_is_not_navigation() {
        let action = navigation_action(&character("="), Code::Equal, Modifiers::empty());
        assert_eq!(action, None);
    }

    #[test]
    fn shift_digit_one_fits_all_by_the_code_whatever_the_character() {
        let abnt2 = navigation_action(&character("!"), Code::Digit1, Modifiers::SHIFT);
        assert_eq!(abnt2, Some(NavigationAction::FitAll));
    }

    #[test]
    fn shift_digit_zero_goes_to_the_origin() {
        let action = navigation_action(&character(")"), Code::Digit0, Modifiers::SHIFT);
        assert_eq!(action, Some(NavigationAction::GoToOrigin));
    }

    #[test]
    fn digit_one_without_shift_is_not_navigation() {
        let action = navigation_action(&character("1"), Code::Digit1, Modifiers::empty());
        assert_eq!(action, None);
    }

    #[test]
    fn control_shift_digit_one_is_not_fit_all() {
        let action = navigation_action(
            &character("!"),
            Code::Digit1,
            Modifiers::CONTROL | Modifiers::SHIFT,
        );
        assert_eq!(action, None);
    }

    #[test]
    fn tool_shortcut_letters_are_not_navigation() {
        let action = navigation_action(&character("v"), Code::KeyV, Modifiers::empty());
        assert_eq!(action, None);
    }

    #[test]
    fn pan_action_moves_the_camera_like_the_mouse_drag() {
        let moved = pan(-140.0, 0.0)
            .applied_to(camera_at_origin(), square_viewport(), None)
            .expect("fits");
        assert_eq!(moved.origin(), world(2.0, 0.0));
    }

    #[test]
    fn zoom_in_then_out_returns_to_the_same_zoom() {
        let size = square_viewport();
        let zoomed = NavigationAction::ZoomIn
            .applied_to(camera_at_origin(), size, None)
            .expect("valid factor");
        assert!((zoomed.zoom().get() - 87.5).abs() < 1e-4);
        let back = NavigationAction::ZoomOut
            .applied_to(zoomed, size, None)
            .expect("valid factor");
        assert!((back.zoom().get() - 70.0).abs() < 1e-3);
    }

    #[test]
    fn fit_all_frames_the_content_with_the_margin() {
        let content = WorldRect::from_corners(world(0.0, 0.0), world(1.0, 1.0));
        let size = ViewportSize::new(196.0, 196.0).expect("valid viewport");
        let framed = NavigationAction::FitAll
            .applied_to(camera_at_origin(), size, Some(content))
            .expect("fits");
        assert!((framed.zoom().get() - 100.0).abs() < 1e-4);
        let origin = framed.origin();
        assert!((origin.x() + 0.48).abs() < 1e-5 && (origin.y() + 0.48).abs() < 1e-5);
    }

    #[test]
    fn fit_all_on_an_empty_map_goes_to_the_origin() {
        let far = Camera::new(world(50.0, -20.0), PixelsPerCell::MAX);
        let moved = NavigationAction::FitAll
            .applied_to(far, square_viewport(), None)
            .expect("fits");
        let expected = far
            .centered_on(world(0.0, 0.0), square_viewport())
            .expect("fits");
        assert_eq!(moved, expected);
    }

    #[test]
    fn go_to_origin_keeps_the_zoom() {
        let far = Camera::new(world(50.0, -20.0), PixelsPerCell::MAX);
        let moved = NavigationAction::GoToOrigin
            .applied_to(far, square_viewport(), None)
            .expect("fits");
        assert_eq!(moved.zoom(), PixelsPerCell::MAX);
        assert_eq!(moved.origin(), world(-0.175, -0.175));
    }
}
