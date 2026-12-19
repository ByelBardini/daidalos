//! O "próximo objeto" da ferramenta Objeto, sem UI: o escolhido no painel, o
//! giro, a escala, o espelho (roda e teclas X e Y) e a tinta da barra, e o
//! [`PlacedObject`] que o clique coloca. O snap é de quem traduz o ponteiro.

use daidalos_core::document::{MapDocument, ObjectId, ObjectScale, PlacedObject, Rotation, Tint};
use daidalos_core::geometry::WorldPoint;
use daidalos_core::lighting::nudge_off_walls;
use dioxus::html::geometry::WheelDelta;
use dioxus::prelude::{Key, Modifiers};

use crate::editor::frame::ObjectChoice;
use crate::editor::object_selection::TintEdit;

/// Quanto um passo da roda com Shift gira.
const TURN_DEGREES: f32 = 15.0;

/// Passos de escala por unidade: um passo da roda com Alt vale 10 %.
const SCALE_STEPS_PER_UNIT: f32 = 10.0;

/// A faixa do [`ObjectScale`] do core, onde a roda para.
const SCALE_LIMITS: (f32, f32) = (0.1, 10.0);

/// O eixo de um espelhamento.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::object_placing::Mirror;
///
/// assert_ne!(Mirror::Horizontal, Mirror::Vertical);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mirror {
    /// Esquerda ↔ direita (`X`).
    Horizontal,
    /// Cima ↔ baixo (`Y`).
    Vertical,
}

/// O que o próximo clique da ferramenta Objeto coloca.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::object_placing::ObjectPlacing;
///
/// assert!(ObjectPlacing::default().choice().is_none());
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectPlacing {
    choice: Option<ObjectChoice>,
    rotation: Rotation,
    scale: ObjectScale,
    flip_x: bool,
    flip_y: bool,
    tint: Option<Tint>,
}

impl Default for ObjectPlacing {
    fn default() -> Self {
        Self {
            choice: None,
            rotation: Rotation::default(),
            scale: ObjectScale::DEFAULT,
            flip_x: false,
            flip_y: false,
            tint: None,
        }
    }
}

impl ObjectPlacing {
    /// O objeto escolhido, se há.
    #[must_use]
    pub const fn choice(&self) -> Option<&ObjectChoice> {
        self.choice.as_ref()
    }

    /// O giro do próximo objeto.
    #[must_use]
    pub const fn rotation(&self) -> Rotation {
        self.rotation
    }

    /// A escala do próximo objeto.
    #[must_use]
    pub const fn scale(&self) -> ObjectScale {
        self.scale
    }

    /// Se o próximo objeto sai espelhado no eixo `axis`.
    #[must_use]
    pub const fn mirrored(&self, axis: Mirror) -> bool {
        match axis {
            Mirror::Horizontal => self.flip_x,
            Mirror::Vertical => self.flip_y,
        }
    }

    /// A tinta do próximo objeto.
    #[must_use]
    pub const fn tint(&self) -> Option<Tint> {
        self.tint
    }

    /// Muda a tinta pela linha "Tinta" da barra.
    pub fn retint(&mut self, edit: TintEdit) {
        self.tint = edit.applied(self.tint);
    }

    /// Escolhe o objeto; giro, escala, espelho e tinta continuam.
    pub fn pick(&mut self, choice: ObjectChoice) {
        self.choice = Some(choice);
    }

    /// Liga ou desliga o espelho do eixo.
    pub const fn mirror(&mut self, axis: Mirror) {
        match axis {
            Mirror::Horizontal => self.flip_x = !self.flip_x,
            Mirror::Vertical => self.flip_y = !self.flip_y,
        }
    }

    /// `X` e `Y` espelham; com Ctrl, Alt ou Meta a tecla é de outro atalho.
    /// Devolve se a tecla foi usada.
    pub fn key(&mut self, key: &Key, modifiers: Modifiers) -> bool {
        let command = Modifiers::CONTROL | Modifiers::ALT | Modifiers::META;
        let Key::Character(text) = key else {
            return false;
        };
        if modifiers.intersects(command) {
            return false;
        }
        let axis = match text.as_str() {
            "x" | "X" => Mirror::Horizontal,
            "y" | "Y" => Mirror::Vertical,
            _ => return false,
        };
        self.mirror(axis);
        true
    }

    /// A roda: com Shift gira 15° (para baixo soma), com Alt muda a escala em
    /// 10 % (para cima aumenta). Devolve `false` sem Shift nem Alt: a roda é
    /// do zoom.
    pub fn wheel(&mut self, delta: WheelDelta, modifiers: Modifiers) -> bool {
        if modifiers.contains(Modifiers::SHIFT) {
            self.turn(wheel_direction(delta));
            return true;
        }
        if modifiers.contains(Modifiers::ALT) {
            self.resize(-wheel_direction(delta));
            return true;
        }
        false
    }

    fn turn(&mut self, direction: f32) {
        let degrees = self.rotation.degrees() + direction * TURN_DEGREES;
        match Rotation::new(degrees) {
            Ok(rotation) => self.rotation = rotation,
            Err(error) => tracing::warn!(%error, "object turn refused"),
        }
    }

    fn resize(&mut self, direction: f32) {
        // Contar em passos inteiros não acumula erro de 0,1 em 0,1.
        let steps = (self.scale.get() * SCALE_STEPS_PER_UNIT).round() + direction;
        let (min, max) = SCALE_LIMITS;
        match ObjectScale::new((steps / SCALE_STEPS_PER_UNIT).clamp(min, max)) {
            Ok(scale) => self.scale = scale,
            Err(error) => tracing::warn!(%error, "object scale refused"),
        }
    }

    /// O que o clique põe no mapa: o objeto em `at` (já com o snap), encostado
    /// fora da parede para o lado de `toward`, o cursor sem snap. A tupla é
    /// `(at, toward)`.
    pub(crate) fn placed_on(
        &self,
        id: ObjectId,
        (at, toward): (WorldPoint, WorldPoint),
        document: &MapDocument,
    ) -> Option<PlacedObject> {
        self.object_at(id, at)
            .map(|object| off_walls(object, toward, document))
    }

    /// O objeto centrado em `position`; sem escolha, nenhum.
    #[must_use]
    pub fn object_at(&self, id: ObjectId, position: WorldPoint) -> Option<PlacedObject> {
        let choice = self.choice.as_ref()?;
        Some(PlacedObject {
            id,
            asset: choice.asset.clone(),
            position,
            size: choice.size,
            rotation: self.rotation,
            scale: self.scale,
            flip_x: self.flip_x,
            flip_y: self.flip_y,
            light: choice.light,
            blocks_light: choice.blocks_light,
            tint: self.tint,
            group: None,
        })
    }
}

/// O objeto aceso posto sobre uma parede vai para o lado de `toward`, para
/// clarear um cômodo só; o apagado fica onde está.
pub(crate) fn off_walls(
    object: PlacedObject,
    toward: WorldPoint,
    document: &MapDocument,
) -> PlacedObject {
    if object.light.is_none() {
        return object;
    }
    let position = nudge_off_walls(object.position, toward, document);
    PlacedObject { position, ..object }
}

/// `1` para baixo (ou direita), `-1` para cima, `0` parado. Com Shift o
/// webview entrega a roda no eixo horizontal, então vale o eixo que mexeu.
pub(crate) fn wheel_direction(delta: WheelDelta) -> f32 {
    let (x, y) = match delta {
        WheelDelta::Pixels(vector) => (vector.x, vector.y),
        WheelDelta::Lines(vector) => (vector.x, vector.y),
        WheelDelta::Pages(vector) => (vector.x, vector.y),
    };
    let moved = if y == 0.0 { x } else { y };
    if moved > 0.0 {
        1.0
    } else if moved < 0.0 {
        -1.0
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests;
