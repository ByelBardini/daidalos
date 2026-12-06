//! O polígono traçado clique a clique, sem UI: fecha no primeiro ponto (a até
//! 8 px de tela), no duplo clique ou no Enter; o Backspace tira o último
//! ponto e o Esc desiste. A distância de tela vem de quem tem a câmera.

use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
use dioxus::prelude::Key;

/// Até quantos pixels de tela do primeiro ponto um clique fecha o polígono.
pub const CLOSE_DISTANCE_PX: f32 = 8.0;

/// O que um passo do traço fez.
#[derive(Debug, Clone, PartialEq)]
pub enum PolygonStep {
    /// O rascunho segue (ponto novo, ponto tirado, ponto repetido ignorado,
    /// desistência).
    Continue,
    /// O polígono fechou: a forma final, e o rascunho recomeça vazio.
    Close(ShapeGeometry),
    /// Fechar daria forma inválida (menos de 3 pontos, área 0): o rascunho
    /// continua como estava.
    Invalid,
}

/// Os pontos do polígono sendo traçado; vazio = nada em traço.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::polygon_drawing::{PolygonDraft, PolygonStep};
/// use daidalos_core::geometry::WorldPoint;
///
/// let mut draft = PolygonDraft::default();
/// draft.click(WorldPoint::new(0.0, 0.0)?, 0.0);
/// draft.click(WorldPoint::new(4.0, 0.0)?, 280.0);
/// draft.click(WorldPoint::new(4.0, 3.0)?, 350.0);
/// assert!(matches!(draft.click(WorldPoint::new(0.1, 0.0)?, 5.0), PolygonStep::Close(_)));
/// assert!(!draft.is_drawing());
/// # Ok::<(), daidalos_core::geometry::WorldError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PolygonDraft {
    points: Vec<WorldPoint>,
}

impl PolygonDraft {
    /// Os pontos até aqui, na ordem do traço.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::polygon_drawing::PolygonDraft;
    ///
    /// assert!(PolygonDraft::default().points().is_empty());
    /// ```
    #[must_use]
    pub fn points(&self) -> &[WorldPoint] {
        &self.points
    }

    /// Há polígono em traço (ao menos um ponto).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::polygon_drawing::PolygonDraft;
    ///
    /// assert!(!PolygonDraft::default().is_drawing());
    /// ```
    #[must_use]
    pub fn is_drawing(&self) -> bool {
        !self.points.is_empty()
    }

    /// Clique em `point`, a `screen_distance_to_first` pixels de tela do
    /// primeiro ponto. Com 3 pontos ou mais, perto do primeiro fecha; igual ao
    /// último é ignorado (o segundo clique do duplo clique); senão, ponto novo.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::polygon_drawing::{PolygonDraft, PolygonStep};
    /// use daidalos_core::geometry::WorldPoint;
    ///
    /// let mut draft = PolygonDraft::default();
    /// assert_eq!(draft.click(WorldPoint::new(1.0, 1.0)?, 0.0), PolygonStep::Continue);
    /// assert_eq!(draft.points().len(), 1);
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    pub fn click(&mut self, point: WorldPoint, screen_distance_to_first: f32) -> PolygonStep {
        if self.points.len() >= 3 && screen_distance_to_first <= CLOSE_DISTANCE_PX {
            return self.close();
        }
        if self.points.last() != Some(&point) {
            self.points.push(point);
        }
        PolygonStep::Continue
    }

    /// Duplo clique: fecha com os pontos que já tem (o ponto do duplo clique
    /// chegou antes, como clique, e não entra de novo).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::polygon_drawing::{PolygonDraft, PolygonStep};
    ///
    /// assert_eq!(PolygonDraft::default().double_click(), PolygonStep::Invalid);
    /// ```
    pub fn double_click(&mut self) -> PolygonStep {
        self.close()
    }

    /// Enter: fecha com os pontos que já tem.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::polygon_drawing::{PolygonDraft, PolygonStep};
    ///
    /// assert_eq!(PolygonDraft::default().enter(), PolygonStep::Invalid);
    /// ```
    pub fn enter(&mut self) -> PolygonStep {
        self.close()
    }

    /// Backspace: tira o último ponto; sem ponto nenhum, nada em traço.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::polygon_drawing::PolygonDraft;
    /// use daidalos_core::geometry::WorldPoint;
    ///
    /// let mut draft = PolygonDraft::default();
    /// draft.click(WorldPoint::new(1.0, 1.0)?, 0.0);
    /// draft.backspace();
    /// assert!(!draft.is_drawing());
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    pub fn backspace(&mut self) {
        self.points.pop();
    }

    /// Esc: desiste do polígono inteiro.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::polygon_drawing::PolygonDraft;
    /// use daidalos_core::geometry::WorldPoint;
    ///
    /// let mut draft = PolygonDraft::default();
    /// draft.click(WorldPoint::new(1.0, 1.0)?, 0.0);
    /// draft.escape();
    /// assert!(!draft.is_drawing());
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    pub fn escape(&mut self) {
        self.points.clear();
    }

    /// A tecla do traço: Enter fecha, Backspace tira um ponto, Esc desiste.
    /// Sem polígono em traço, ou outra tecla, `None` (a tecla segue para os
    /// outros atalhos).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::polygon_drawing::PolygonDraft;
    /// use dioxus::prelude::Key;
    ///
    /// assert_eq!(PolygonDraft::default().key(&Key::Enter), None);
    /// ```
    pub fn key(&mut self, key: &Key) -> Option<PolygonStep> {
        if !self.is_drawing() {
            return None;
        }
        match key {
            Key::Enter => Some(self.enter()),
            Key::Backspace => {
                self.backspace();
                Some(PolygonStep::Continue)
            }
            Key::Escape => {
                self.escape();
                Some(PolygonStep::Continue)
            }
            _ => None,
        }
    }

    /// Fecha: forma válida esvazia o rascunho; inválida o mantém.
    fn close(&mut self) -> PolygonStep {
        match ShapeGeometry::polygon(self.points.clone()) {
            Ok(shape) => {
                self.points.clear();
                PolygonStep::Close(shape)
            }
            Err(error) => {
                tracing::debug!(%error, "polygon not closed");
                PolygonStep::Invalid
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use daidalos_core::geometry::ShapeView;

    use super::*;

    fn point(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).expect("finite")
    }

    /// Um triângulo de três cliques longe do primeiro ponto.
    fn triangle() -> PolygonDraft {
        let mut draft = PolygonDraft::default();
        for (x, y) in [(0.0, 0.0), (4.0, 0.0), (4.0, 3.0)] {
            assert_eq!(draft.click(point(x, y), 200.0), PolygonStep::Continue);
        }
        draft
    }

    fn closed_points(step: PolygonStep) -> usize {
        let shape = match step {
            PolygonStep::Close(shape) => Some(shape),
            PolygonStep::Continue | PolygonStep::Invalid => None,
        };
        let shape = shape.expect("the step closes the polygon");
        match shape.view() {
            ShapeView::Polygon(points) => points.len(),
            ShapeView::Rect(_) | ShapeView::Ellipse { .. } => 0,
        }
    }

    #[test]
    fn click_near_the_first_point_closes_with_three_points() {
        let mut draft = triangle();
        assert_eq!(closed_points(draft.click(point(0.05, 0.0), 5.0)), 3);
        assert!(!draft.is_drawing());
    }

    #[test]
    fn click_farther_than_8_px_adds_a_point() {
        let mut draft = triangle();
        assert_eq!(draft.click(point(0.2, 0.0), 12.0), PolygonStep::Continue);
        assert_eq!(draft.points().len(), 4);
    }

    #[test]
    fn near_the_first_point_with_two_points_is_just_another_point() {
        let mut draft = PolygonDraft::default();
        draft.click(point(0.0, 0.0), 0.0);
        draft.click(point(4.0, 0.0), 280.0);
        assert_eq!(draft.click(point(0.05, 0.0), 3.0), PolygonStep::Continue);
        assert_eq!(draft.points().len(), 3);
    }

    #[test]
    fn double_click_closes_without_the_repeated_point() {
        let mut draft = triangle();
        assert_eq!(draft.click(point(4.0, 3.0), 350.0), PolygonStep::Continue);
        assert_eq!(closed_points(draft.double_click()), 3);
    }

    #[test]
    fn enter_closes_and_with_two_points_is_invalid() {
        let mut draft = triangle();
        assert_eq!(closed_points(draft.enter()), 3);
        let mut short = PolygonDraft::default();
        short.click(point(0.0, 0.0), 0.0);
        short.click(point(1.0, 0.0), 70.0);
        assert_eq!(short.enter(), PolygonStep::Invalid);
        assert_eq!(short.points().len(), 2);
    }

    #[test]
    fn backspace_takes_the_last_point_and_on_empty_gives_up() {
        let mut draft = triangle();
        draft.backspace();
        assert_eq!(draft.points(), &[point(0.0, 0.0), point(4.0, 0.0)]);
        draft.backspace();
        draft.backspace();
        draft.backspace();
        assert!(!draft.is_drawing());
    }

    #[test]
    fn escape_gives_up() {
        let mut draft = triangle();
        draft.escape();
        assert!(!draft.is_drawing());
    }

    #[test]
    fn collinear_points_are_invalid_and_the_draft_stays() {
        let mut draft = PolygonDraft::default();
        for (x, y) in [(0.0, 0.0), (1.0, 1.0), (2.0, 2.0)] {
            draft.click(point(x, y), 200.0);
        }
        assert_eq!(draft.enter(), PolygonStep::Invalid);
        assert_eq!(draft.points().len(), 3);
    }

    #[test]
    fn keys_drive_the_draft_only_while_drawing() {
        let mut idle = PolygonDraft::default();
        assert_eq!(idle.key(&Key::Backspace), None);
        let mut draft = triangle();
        assert_eq!(draft.key(&Key::Tab), None);
        assert_eq!(draft.key(&Key::Backspace), Some(PolygonStep::Continue));
        assert_eq!(draft.points().len(), 2);
        assert_eq!(draft.key(&Key::Enter), Some(PolygonStep::Invalid));
        assert_eq!(draft.key(&Key::Escape), Some(PolygonStep::Continue));
        assert!(!draft.is_drawing());
    }

    #[test]
    fn enter_key_closes() {
        let mut draft = triangle();
        assert_eq!(closed_points(draft.key(&Key::Enter).expect("drawing")), 3);
    }
}
