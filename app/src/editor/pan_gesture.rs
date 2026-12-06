//! O gesto de pan do viewport como máquina de estados pura: os botões do
//! meio e direito arrastam sempre; o esquerdo, com o espaço segurado ou com
//! a ferramenta Mão. Também converte a
//! roda do mouse em fator de zoom. Nada aqui conhece o Dioxus além do botão.

use dioxus::html::input_data::MouseButton;
use dioxus::prelude::Key;

use crate::editor::camera::{CameraError, ScreenDelta, ScreenPoint};

/// Pixels de roda que dobram (ou dividem por dois) o zoom.
const WHEEL_PIXELS_PER_DOUBLING: f32 = 500.0;

/// Teto do giro de roda num evento só: um salto do driver não estoura o zoom.
const WHEEL_PIXELS_CAP: f32 = 1_000.0;

/// Quem começou o arraste: o espaço solto só encerra o arraste dele.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DragTrigger {
    Middle,
    Secondary,
    SpaceAndPrimary,
    HandPrimary,
}

impl DragTrigger {
    const fn button(self) -> MouseButton {
        match self {
            Self::Middle => MouseButton::Auxiliary,
            Self::Secondary => MouseButton::Secondary,
            Self::SpaceAndPrimary | Self::HandPrimary => MouseButton::Primary,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Drag {
    trigger: DragTrigger,
    last: ScreenPoint,
}

/// Estado do gesto de pan: espaço segurado e o arraste em curso.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::camera::{ScreenDelta, ScreenPoint};
/// use daidalos_app::editor::pan_gesture::PanGesture;
/// use dioxus::html::input_data::MouseButton;
///
/// let mut gesture = PanGesture::default();
/// gesture.press_button(MouseButton::Auxiliary, ScreenPoint::new(100.0, 100.0)?, false);
/// let delta = gesture.move_to(ScreenPoint::new(130.0, 90.0)?)?;
/// assert_eq!(delta, Some(ScreenDelta::new(30.0, -10.0)?));
/// # Ok::<(), daidalos_app::editor::camera::CameraError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PanGesture {
    space_held: bool,
    drag: Option<Drag>,
}

impl PanGesture {
    /// O espaço desceu: o botão esquerdo passa a arrastar.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::pan_gesture::PanGesture;
    ///
    /// let mut gesture = PanGesture::default();
    /// gesture.press_space();
    /// assert!(gesture.is_space_held());
    /// ```
    pub const fn press_space(&mut self) {
        self.space_held = true;
    }

    /// O espaço subiu: encerra o arraste que ele começou.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::pan_gesture::PanGesture;
    ///
    /// let mut gesture = PanGesture::default();
    /// gesture.press_space();
    /// gesture.release_space();
    /// assert!(!gesture.is_space_held());
    /// ```
    pub fn release_space(&mut self) {
        self.space_held = false;
        if self.trigger() == Some(DragTrigger::SpaceAndPrimary) {
            self.drag = None;
        }
    }

    /// Botão desceu em `at`: o do meio e o direito começam a arrastar em
    /// qualquer ferramenta; o esquerdo, com o espaço segurado ou com
    /// `hand_tool` (a Mão ativa). Devolve se começou (o chamador então segura
    /// o evento).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::ScreenPoint;
    /// use daidalos_app::editor::pan_gesture::PanGesture;
    /// use dioxus::html::input_data::MouseButton;
    ///
    /// let mut gesture = PanGesture::default();
    /// assert!(!gesture.press_button(MouseButton::Primary, ScreenPoint::new(0.0, 0.0)?, false));
    /// assert!(gesture.press_button(MouseButton::Secondary, ScreenPoint::new(0.0, 0.0)?, false));
    /// # Ok::<(), daidalos_app::editor::camera::CameraError>(())
    /// ```
    pub fn press_button(&mut self, button: MouseButton, at: ScreenPoint, hand_tool: bool) -> bool {
        let trigger = match button {
            MouseButton::Auxiliary => DragTrigger::Middle,
            MouseButton::Secondary => DragTrigger::Secondary,
            MouseButton::Primary if hand_tool => DragTrigger::HandPrimary,
            MouseButton::Primary if self.space_held => DragTrigger::SpaceAndPrimary,
            _ => return false,
        };
        self.drag = Some(Drag { trigger, last: at });
        true
    }

    /// Botão subiu: encerra o arraste que ele começou.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::ScreenPoint;
    /// use daidalos_app::editor::pan_gesture::PanGesture;
    /// use dioxus::html::input_data::MouseButton;
    ///
    /// let mut gesture = PanGesture::default();
    /// gesture.press_button(MouseButton::Auxiliary, ScreenPoint::new(0.0, 0.0)?, false);
    /// gesture.release_button(MouseButton::Auxiliary);
    /// assert!(!gesture.is_dragging());
    /// # Ok::<(), daidalos_app::editor::camera::CameraError>(())
    /// ```
    pub fn release_button(&mut self, button: MouseButton) {
        if self.trigger().map(DragTrigger::button) == Some(button) {
            self.drag = None;
        }
    }

    /// Encerra qualquer arraste (o cursor saiu do viewport).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::ScreenPoint;
    /// use daidalos_app::editor::pan_gesture::PanGesture;
    /// use dioxus::html::input_data::MouseButton;
    ///
    /// let mut gesture = PanGesture::default();
    /// gesture.press_button(MouseButton::Auxiliary, ScreenPoint::new(0.0, 0.0)?, false);
    /// gesture.cancel_drag();
    /// assert!(!gesture.is_dragging());
    /// # Ok::<(), daidalos_app::editor::camera::CameraError>(())
    /// ```
    pub const fn cancel_drag(&mut self) {
        self.drag = None;
    }

    /// O cursor foi a `at`: com arraste, o deslocamento desde o último ponto.
    ///
    /// # Errors
    ///
    /// [`CameraError::NonFiniteScreen`] quando a diferença estoura `f32`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::ScreenPoint;
    /// use daidalos_app::editor::pan_gesture::PanGesture;
    ///
    /// let mut gesture = PanGesture::default();
    /// assert_eq!(gesture.move_to(ScreenPoint::new(5.0, 5.0)?)?, None);
    /// # Ok::<(), daidalos_app::editor::camera::CameraError>(())
    /// ```
    pub fn move_to(&mut self, at: ScreenPoint) -> Result<Option<ScreenDelta>, CameraError> {
        let Some(drag) = self.drag.as_mut() else {
            return Ok(None);
        };
        let delta = ScreenDelta::new(at.x() - drag.last.x(), at.y() - drag.last.y())?;
        drag.last = at;
        Ok(Some(delta))
    }

    /// Há arraste em curso (o viewport mostra a mão fechada).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::pan_gesture::PanGesture;
    ///
    /// assert!(!PanGesture::default().is_dragging());
    /// ```
    #[must_use]
    pub const fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// O espaço está segurado (o viewport mostra a mão aberta).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::pan_gesture::PanGesture;
    ///
    /// assert!(!PanGesture::default().is_space_held());
    /// ```
    #[must_use]
    pub const fn is_space_held(&self) -> bool {
        self.space_held
    }

    fn trigger(&self) -> Option<DragTrigger> {
        self.drag.map(|drag| drag.trigger)
    }
}

/// A tecla que, segurada, faz o botão esquerdo arrastar a vista: o espaço.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::pan_gesture::is_pan_key;
/// use dioxus::prelude::Key;
///
/// assert!(is_pan_key(&Key::Character(" ".to_owned())));
/// assert!(!is_pan_key(&Key::Character("w".to_owned())));
/// ```
#[must_use]
pub fn is_pan_key(key: &Key) -> bool {
    matches!(key, Key::Character(text) if text == " ")
}

/// Fator de zoom de um giro de roda em pixels: para cima (`delta_y` negativo)
/// aproxima, para baixo afasta, e giros opostos iguais se anulam.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::pan_gesture::wheel_zoom_factor;
///
/// assert!(wheel_zoom_factor(-100.0) > 1.0);
/// assert!(wheel_zoom_factor(100.0) < 1.0);
/// assert_eq!(wheel_zoom_factor(f32::NAN), 1.0);
/// ```
#[must_use]
pub fn wheel_zoom_factor(delta_y: f32) -> f32 {
    if delta_y.is_nan() {
        return 1.0;
    }
    let capped = delta_y.clamp(-WHEEL_PIXELS_CAP, WHEEL_PIXELS_CAP);
    (-capped / WHEEL_PIXELS_PER_DOUBLING).exp2()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: f32, y: f32) -> ScreenPoint {
        ScreenPoint::new(x, y).expect("test coordinates are finite")
    }

    fn delta(x: f32, y: f32) -> ScreenDelta {
        ScreenDelta::new(x, y).expect("test deltas are finite")
    }

    #[test]
    fn middle_button_drags_by_the_cursor_movement() {
        let mut gesture = PanGesture::default();
        assert!(gesture.press_button(MouseButton::Auxiliary, point(100.0, 100.0), false));
        assert_eq!(
            gesture.move_to(point(130.0, 90.0)),
            Ok(Some(delta(30.0, -10.0)))
        );
        assert_eq!(
            gesture.move_to(point(131.0, 90.0)),
            Ok(Some(delta(1.0, 0.0)))
        );
    }

    #[test]
    fn releasing_the_middle_button_stops_the_drag() {
        let mut gesture = PanGesture::default();
        gesture.press_button(MouseButton::Auxiliary, point(0.0, 0.0), false);
        gesture.release_button(MouseButton::Auxiliary);
        assert_eq!(gesture.move_to(point(50.0, 50.0)), Ok(None));
    }

    #[test]
    fn primary_button_drags_while_space_is_held() {
        let mut gesture = PanGesture::default();
        gesture.press_space();
        assert!(gesture.press_button(MouseButton::Primary, point(10.0, 10.0), false));
        assert_eq!(
            gesture.move_to(point(0.0, 25.0)),
            Ok(Some(delta(-10.0, 15.0)))
        );
    }

    #[test]
    fn releasing_space_mid_drag_ends_it() {
        let mut gesture = PanGesture::default();
        gesture.press_space();
        gesture.press_button(MouseButton::Primary, point(10.0, 10.0), false);
        gesture.release_space();
        assert!(!gesture.is_dragging());
        assert_eq!(gesture.move_to(point(40.0, 40.0)), Ok(None));
    }

    #[test]
    fn releasing_space_keeps_a_middle_button_drag() {
        let mut gesture = PanGesture::default();
        gesture.press_space();
        gesture.press_button(MouseButton::Auxiliary, point(0.0, 0.0), false);
        gesture.release_space();
        assert_eq!(gesture.move_to(point(5.0, 0.0)), Ok(Some(delta(5.0, 0.0))));
    }

    #[test]
    fn primary_button_without_space_does_not_drag() {
        let mut gesture = PanGesture::default();
        assert!(!gesture.press_button(MouseButton::Primary, point(10.0, 10.0), false));
        assert_eq!(gesture.move_to(point(40.0, 40.0)), Ok(None));
    }

    #[test]
    fn other_button_release_keeps_the_drag() {
        let mut gesture = PanGesture::default();
        gesture.press_button(MouseButton::Auxiliary, point(0.0, 0.0), false);
        gesture.release_button(MouseButton::Primary);
        assert!(gesture.is_dragging());
    }

    #[test]
    fn cancel_drag_ends_any_drag() {
        let mut gesture = PanGesture::default();
        gesture.press_space();
        gesture.press_button(MouseButton::Primary, point(0.0, 0.0), false);
        gesture.cancel_drag();
        assert!(!gesture.is_dragging());
        assert!(gesture.is_space_held());
    }

    #[test]
    fn only_space_is_the_pan_key() {
        assert!(is_pan_key(&Key::Character(" ".to_owned())));
        assert!(!is_pan_key(&Key::Character("v".to_owned())));
        assert!(!is_pan_key(&Key::Enter));
    }

    #[test]
    fn wheel_up_zooms_in_and_down_zooms_out() {
        assert!(wheel_zoom_factor(-100.0) > 1.0);
        assert!(wheel_zoom_factor(100.0) < 1.0);
        assert!((wheel_zoom_factor(0.0) - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn opposite_wheel_turns_cancel_out() {
        let product = wheel_zoom_factor(-100.0) * wheel_zoom_factor(100.0);
        assert!((product - 1.0).abs() <= 1e-6, "{product}");
    }

    #[test]
    fn huge_wheel_jump_is_capped() {
        assert!((wheel_zoom_factor(-1e30) - 4.0).abs() < 1e-6);
        assert!(wheel_zoom_factor(f32::INFINITY).is_finite());
    }

    #[test]
    fn secondary_button_drags_with_any_tool() {
        let mut gesture = PanGesture::default();
        assert!(gesture.press_button(MouseButton::Secondary, point(20.0, 20.0), false));
        assert_eq!(
            gesture.move_to(point(30.0, 5.0)),
            Ok(Some(delta(10.0, -15.0)))
        );
        gesture.release_button(MouseButton::Secondary);
        assert!(!gesture.is_dragging());
    }

    #[test]
    fn primary_button_drags_with_the_hand_tool() {
        let mut gesture = PanGesture::default();
        assert!(gesture.press_button(MouseButton::Primary, point(0.0, 0.0), true));
        assert_eq!(gesture.move_to(point(7.0, 3.0)), Ok(Some(delta(7.0, 3.0))));
    }

    #[test]
    fn releasing_space_keeps_a_hand_tool_drag() {
        let mut gesture = PanGesture::default();
        gesture.press_space();
        gesture.press_button(MouseButton::Primary, point(0.0, 0.0), true);
        gesture.release_space();
        assert!(gesture.is_dragging());
        gesture.release_button(MouseButton::Primary);
        assert!(!gesture.is_dragging());
    }

    #[test]
    fn primary_release_keeps_a_secondary_drag() {
        let mut gesture = PanGesture::default();
        gesture.press_button(MouseButton::Secondary, point(0.0, 0.0), false);
        gesture.release_button(MouseButton::Primary);
        assert!(gesture.is_dragging());
    }
}
