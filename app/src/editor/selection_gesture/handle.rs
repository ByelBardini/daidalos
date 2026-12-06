//! As 8 alças da caixa da seleção e o cursor da ferramenta Selecionar.

use daidalos_core::geometry::{WorldError, WorldPoint, WorldRect};

/// Onde a alça fica num eixo da caixa: no lado menor, no meio ou no maior.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Edge {
    Min,
    Mid,
    Max,
}

/// Uma das 8 alças da caixa da seleção.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionHandle {
    /// Canto superior esquerdo.
    TopLeft,
    /// Meio do lado de cima.
    Top,
    /// Canto superior direito.
    TopRight,
    /// Meio do lado direito.
    Right,
    /// Canto inferior direito.
    BottomRight,
    /// Meio do lado de baixo.
    Bottom,
    /// Canto inferior esquerdo.
    BottomLeft,
    /// Meio do lado esquerdo.
    Left,
}

impl SelectionHandle {
    /// As 8 alças, no sentido horário a partir do canto superior esquerdo.
    pub const ALL: [Self; 8] = [
        Self::TopLeft,
        Self::Top,
        Self::TopRight,
        Self::Right,
        Self::BottomRight,
        Self::Bottom,
        Self::BottomLeft,
        Self::Left,
    ];

    pub(super) const fn edges(self) -> (Edge, Edge) {
        match self {
            Self::TopLeft => (Edge::Min, Edge::Min),
            Self::Top => (Edge::Mid, Edge::Min),
            Self::TopRight => (Edge::Max, Edge::Min),
            Self::Right => (Edge::Max, Edge::Mid),
            Self::BottomRight => (Edge::Max, Edge::Max),
            Self::Bottom => (Edge::Mid, Edge::Max),
            Self::BottomLeft => (Edge::Min, Edge::Max),
            Self::Left => (Edge::Min, Edge::Mid),
        }
    }

    /// Se é alça de canto (só nelas o Shift mantém a proporção).
    #[must_use]
    pub const fn is_corner(self) -> bool {
        !matches!(self, Self::Top | Self::Right | Self::Bottom | Self::Left)
    }

    /// O ponto do mundo onde a alça fica na caixa `bounds`.
    ///
    /// # Errors
    ///
    /// [`WorldError`] quando o meio da caixa sai do alcance de `f32`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::selection_gesture::SelectionHandle;
    /// use daidalos_core::geometry::{WorldPoint, WorldRect};
    ///
    /// let room = WorldRect::from_corners(WorldPoint::new(1.0, 1.0)?, WorldPoint::new(9.0, 7.0)?);
    /// assert_eq!(SelectionHandle::Right.position(room)?, WorldPoint::new(9.0, 4.0)?);
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    pub fn position(self, bounds: WorldRect) -> Result<WorldPoint, WorldError> {
        let (ex, ey) = self.edges();
        let center = bounds.center();
        let pick = |edge, min, mid, max| match edge {
            Edge::Min => min,
            Edge::Mid => mid,
            Edge::Max => max,
        };
        let (min, max) = (bounds.min(), bounds.max());
        WorldPoint::new(
            pick(ex, min.x(), center.x(), max.x()),
            pick(ey, min.y(), center.y(), max.y()),
        )
    }
}

/// O cursor do viewport com a Selecionar: mover sobre forma selecionada ou
/// redimensionar numa alça.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionCursor {
    /// Sobre uma forma selecionada, ou movendo.
    Move,
    /// Sobre uma alça, ou redimensionando por ela.
    Resize(SelectionHandle),
}

impl SelectionCursor {
    /// A classe do `main` do viewport que troca o cursor (`theme.css`).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::selection_gesture::{SelectionCursor, SelectionHandle};
    ///
    /// let corner = SelectionCursor::Resize(SelectionHandle::BottomRight);
    /// assert_eq!(corner.class(), "editor-viewport--resize-nwse");
    /// ```
    #[must_use]
    pub const fn class(self) -> &'static str {
        match self {
            Self::Move => "editor-viewport--move",
            Self::Resize(SelectionHandle::TopLeft | SelectionHandle::BottomRight) => {
                "editor-viewport--resize-nwse"
            }
            Self::Resize(SelectionHandle::TopRight | SelectionHandle::BottomLeft) => {
                "editor-viewport--resize-nesw"
            }
            Self::Resize(SelectionHandle::Left | SelectionHandle::Right) => {
                "editor-viewport--resize-ew"
            }
            Self::Resize(SelectionHandle::Top | SelectionHandle::Bottom) => {
                "editor-viewport--resize-ns"
            }
        }
    }
}
