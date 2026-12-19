//! A câmera do editor: o único lugar do app com a conta mundo ↔ tela.
//!
//! O mundo é medido em células (`WorldPoint`); a tela, em pixels a partir do
//! canto superior esquerdo do viewport. A câmera guarda o ponto do mundo que
//! cai nesse canto (`origin`) e o zoom (`PixelsPerCell`, 70 px = 100 %).

use daidalos_core::geometry::{CellCoord, PixelsPerCell, WorldError, WorldPoint};
use thiserror::Error;

/// Ponto da tela em pixels, a partir do canto superior esquerdo do viewport.
/// Sempre finito.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::camera::ScreenPoint;
///
/// let cursor = ScreenPoint::new(300.0, 200.0)?;
/// assert_eq!((cursor.x(), cursor.y()), (300.0, 200.0));
/// # Ok::<(), daidalos_app::editor::camera::CameraError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenPoint {
    x: f32,
    y: f32,
}

/// Deslocamento na tela em pixels (o arrasto do pan). Sempre finito.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::camera::ScreenDelta;
///
/// assert!(ScreenDelta::new(-140.0, 70.0).is_ok());
/// assert!(ScreenDelta::new(f32::NAN, 0.0).is_err());
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenDelta {
    x: f32,
    y: f32,
}

/// Tamanho do viewport em pixels: finito e não negativo.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::camera::ViewportSize;
///
/// assert!(ViewportSize::new(956.0, 718.0).is_ok());
/// assert!(ViewportSize::new(-1.0, 718.0).is_err());
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportSize {
    width: f32,
    height: f32,
}

/// Faixa retangular de células, da primeira à última, as duas incluídas.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::camera::{Camera, ViewportSize};
/// use daidalos_core::geometry::{CellCoord, PixelsPerCell, WorldPoint};
///
/// let camera = Camera::new(WorldPoint::new(0.0, 0.0)?, PixelsPerCell::DEFAULT);
/// let cells = camera.visible_cells(ViewportSize::new(140.0, 70.0)?)?;
/// assert_eq!((cells.first(), cells.last()), (CellCoord::new(0, 0), CellCoord::new(2, 1)));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellRange {
    first: CellCoord,
    last: CellCoord,
}

/// Entrada ou resultado inválido da câmera, citando o valor recebido.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::camera::{Camera, CameraError, ScreenPoint};
/// use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
///
/// let mut camera = Camera::new(WorldPoint::new(0.0, 0.0)?, PixelsPerCell::DEFAULT);
/// let refused = camera.zoom_at(ScreenPoint::new(0.0, 0.0)?, 0.0).unwrap_err();
/// assert_eq!(refused, CameraError::InvalidZoomFactor { factor: 0.0 });
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Error)]
pub enum CameraError {
    /// Fator de zoom `NaN`, infinito, zero ou negativo.
    #[error("zoom factor must be finite and greater than 0, got {factor}")]
    InvalidZoomFactor {
        /// O fator recusado.
        factor: f32,
    },
    /// Ponto ou deslocamento de tela com coordenada não finita.
    #[error("screen coordinates must be finite, got ({x}, {y})")]
    NonFiniteScreen {
        /// Coordenada horizontal recebida.
        x: f32,
        /// Coordenada vertical recebida.
        y: f32,
    },
    /// Viewport com lado negativo ou não finito.
    #[error("viewport size must be finite and >= 0, got {width}x{height}")]
    InvalidViewport {
        /// Largura recebida.
        width: f32,
        /// Altura recebida.
        height: f32,
    },
    /// A conversão saiu do mundo representável (coordenada estourou).
    #[error(transparent)]
    World(#[from] WorldError),
}

/// A câmera do editor: o ponto do mundo no canto superior esquerdo do
/// viewport e o zoom.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::camera::{Camera, ScreenPoint};
/// use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
///
/// let camera = Camera::new(WorldPoint::new(0.0, 0.0)?, PixelsPerCell::DEFAULT);
/// let screen = camera.world_to_screen(WorldPoint::new(1.0, 2.0)?)?;
/// assert_eq!(screen, ScreenPoint::new(70.0, 140.0)?);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    origin: WorldPoint,
    zoom: PixelsPerCell,
}

/// Recusa coordenada de tela não finita.
fn check_finite_screen(x: f32, y: f32) -> Result<(), CameraError> {
    if x.is_finite() && y.is_finite() {
        return Ok(());
    }
    Err(CameraError::NonFiniteScreen { x, y })
}

impl ScreenPoint {
    /// Aceita coordenadas finitas, em pixels.
    ///
    /// # Errors
    ///
    /// [`CameraError::NonFiniteScreen`] quando `x` ou `y` não é finito.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::ScreenPoint;
    ///
    /// assert!(ScreenPoint::new(f32::INFINITY, 0.0).is_err());
    /// ```
    pub fn new(x: f32, y: f32) -> Result<Self, CameraError> {
        check_finite_screen(x, y)?;
        Ok(Self { x, y })
    }

    /// Coordenada horizontal, em pixels.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::ScreenPoint;
    ///
    /// assert_eq!(ScreenPoint::new(3.0, 4.0)?.x(), 3.0);
    /// # Ok::<(), daidalos_app::editor::camera::CameraError>(())
    /// ```
    #[must_use]
    pub const fn x(self) -> f32 {
        self.x
    }

    /// Coordenada vertical, em pixels.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::ScreenPoint;
    ///
    /// assert_eq!(ScreenPoint::new(3.0, 4.0)?.y(), 4.0);
    /// # Ok::<(), daidalos_app::editor::camera::CameraError>(())
    /// ```
    #[must_use]
    pub const fn y(self) -> f32 {
        self.y
    }
}

impl ScreenDelta {
    /// Aceita um deslocamento finito, em pixels.
    ///
    /// # Errors
    ///
    /// [`CameraError::NonFiniteScreen`] quando `x` ou `y` não é finito.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::ScreenDelta;
    ///
    /// assert!(ScreenDelta::new(10.0, -5.0).is_ok());
    /// ```
    pub fn new(x: f32, y: f32) -> Result<Self, CameraError> {
        check_finite_screen(x, y)?;
        Ok(Self { x, y })
    }
}

impl ViewportSize {
    /// Aceita largura e altura finitas e não negativas, em pixels.
    ///
    /// # Errors
    ///
    /// [`CameraError::InvalidViewport`] com lado negativo, `NaN` ou infinito.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::ViewportSize;
    ///
    /// assert!(ViewportSize::new(0.0, 0.0).is_ok());
    /// assert!(ViewportSize::new(f32::NAN, 10.0).is_err());
    /// ```
    pub fn new(width: f32, height: f32) -> Result<Self, CameraError> {
        let valid_side = |side: f32| side.is_finite() && side >= 0.0;
        if !valid_side(width) || !valid_side(height) {
            return Err(CameraError::InvalidViewport { width, height });
        }
        Ok(Self { width, height })
    }

    /// Largura e altura em pixels.
    pub(crate) const fn sides(self) -> (f32, f32) {
        (self.width, self.height)
    }
}

impl CellRange {
    /// A célula do canto superior esquerdo.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::{Camera, ViewportSize};
    /// use daidalos_core::geometry::{CellCoord, PixelsPerCell, WorldPoint};
    ///
    /// let camera = Camera::new(WorldPoint::new(-0.5, -0.5)?, PixelsPerCell::DEFAULT);
    /// let cells = camera.visible_cells(ViewportSize::new(10.0, 10.0)?)?;
    /// assert_eq!(cells.first(), CellCoord::new(-1, -1));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn first(self) -> CellCoord {
        self.first
    }

    /// A célula do canto inferior direito.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::{Camera, ViewportSize};
    /// use daidalos_core::geometry::{CellCoord, PixelsPerCell, WorldPoint};
    ///
    /// let camera = Camera::new(WorldPoint::new(0.0, 0.0)?, PixelsPerCell::DEFAULT);
    /// let cells = camera.visible_cells(ViewportSize::new(956.0, 718.0)?)?;
    /// assert_eq!(cells.last(), CellCoord::new(13, 10));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn last(self) -> CellCoord {
        self.last
    }
}

impl Camera {
    /// Câmera com `origin` no canto superior esquerdo do viewport e o zoom dado.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::Camera;
    /// use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
    ///
    /// let camera = Camera::new(WorldPoint::new(0.0, 0.0)?, PixelsPerCell::DEFAULT);
    /// assert_eq!(camera.zoom(), PixelsPerCell::DEFAULT);
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    #[must_use]
    pub const fn new(origin: WorldPoint, zoom: PixelsPerCell) -> Self {
        Self { origin, zoom }
    }

    /// O ponto do mundo no canto superior esquerdo do viewport.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::Camera;
    /// use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
    ///
    /// let origin = WorldPoint::new(2.0, -1.0)?;
    /// assert_eq!(Camera::new(origin, PixelsPerCell::DEFAULT).origin(), origin);
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    #[must_use]
    pub const fn origin(self) -> WorldPoint {
        self.origin
    }

    /// O zoom atual, em pixels por célula.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::Camera;
    /// use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
    ///
    /// let camera = Camera::new(WorldPoint::new(0.0, 0.0)?, PixelsPerCell::MAX);
    /// assert_eq!(camera.zoom(), PixelsPerCell::MAX);
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    #[must_use]
    pub const fn zoom(self) -> PixelsPerCell {
        self.zoom
    }

    /// O zoom em porcentagem: 70 px por célula é 100 %.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::Camera;
    /// use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
    ///
    /// let camera = Camera::new(WorldPoint::new(0.0, 0.0)?, PixelsPerCell::DEFAULT);
    /// assert_eq!(camera.zoom_percent(), 100.0);
    /// # Ok::<(), daidalos_core::geometry::WorldError>(())
    /// ```
    #[must_use]
    pub fn zoom_percent(self) -> f32 {
        self.zoom.get() / PixelsPerCell::DEFAULT.get() * 100.0
    }

    /// Converte um ponto do mundo para a tela.
    ///
    /// # Errors
    ///
    /// [`CameraError::NonFiniteScreen`] quando o resultado estoura `f32`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::{Camera, ScreenPoint};
    /// use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
    ///
    /// let camera = Camera::new(WorldPoint::new(1.0, 1.0)?, PixelsPerCell::DEFAULT);
    /// let screen = camera.world_to_screen(WorldPoint::new(0.0, 0.0)?)?;
    /// assert_eq!(screen, ScreenPoint::new(-70.0, -70.0)?);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn world_to_screen(self, point: WorldPoint) -> Result<ScreenPoint, CameraError> {
        let scale = self.zoom.get();
        ScreenPoint::new(
            (point.x() - self.origin.x()) * scale,
            (point.y() - self.origin.y()) * scale,
        )
    }

    /// Converte um ponto da tela para o mundo.
    ///
    /// # Errors
    ///
    /// [`CameraError::World`] quando o resultado estoura `f32`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::{Camera, ScreenPoint};
    /// use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
    ///
    /// let camera = Camera::new(WorldPoint::new(0.0, 0.0)?, PixelsPerCell::DEFAULT);
    /// let world = camera.screen_to_world(ScreenPoint::new(70.0, 140.0)?)?;
    /// assert_eq!(world, WorldPoint::new(1.0, 2.0)?);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn screen_to_world(self, point: ScreenPoint) -> Result<WorldPoint, CameraError> {
        let scale = self.zoom.get();
        let world = WorldPoint::new(
            self.origin.x() + point.x() / scale,
            self.origin.y() + point.y() / scale,
        )?;
        Ok(world)
    }

    /// Arrasta a vista: o conteúdo acompanha o cursor, então a origem anda
    /// ao contrário do deslocamento. Com erro, a câmera fica como estava.
    ///
    /// # Errors
    ///
    /// [`CameraError::World`] quando a nova origem estoura `f32`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::{Camera, ScreenDelta};
    /// use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
    ///
    /// let mut camera = Camera::new(WorldPoint::new(0.0, 0.0)?, PixelsPerCell::DEFAULT);
    /// camera.pan_by(ScreenDelta::new(-140.0, 70.0)?)?;
    /// assert_eq!(camera.origin(), WorldPoint::new(2.0, -1.0)?);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn pan_by(&mut self, delta: ScreenDelta) -> Result<(), CameraError> {
        let scale = self.zoom.get();
        self.origin = WorldPoint::new(
            self.origin.x() - delta.x / scale,
            self.origin.y() - delta.y / scale,
        )?;
        Ok(())
    }

    /// Multiplica o zoom por `factor`, travado em `10..=400` px por célula,
    /// mantendo sob o cursor o mesmo ponto do mundo (a roda do mouse).
    /// Com erro, a câmera fica como estava.
    ///
    /// # Errors
    ///
    /// [`CameraError::InvalidZoomFactor`] com `factor` `NaN`, infinito, zero ou
    /// negativo; [`CameraError::World`] quando a nova origem estoura `f32`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::{Camera, ScreenPoint};
    /// use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
    ///
    /// let mut camera = Camera::new(WorldPoint::new(0.0, 0.0)?, PixelsPerCell::DEFAULT);
    /// camera.zoom_at(ScreenPoint::new(300.0, 200.0)?, 2.0)?;
    /// assert_eq!(camera.zoom().get(), 140.0);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn zoom_at(&mut self, cursor: ScreenPoint, factor: f32) -> Result<(), CameraError> {
        if !factor.is_finite() || factor <= 0.0 {
            return Err(CameraError::InvalidZoomFactor { factor });
        }
        let anchor = self.screen_to_world(cursor)?;
        let zoom = PixelsPerCell::clamped(self.zoom.get() * factor);
        let origin = WorldPoint::new(
            anchor.x() - cursor.x / zoom.get(),
            anchor.y() - cursor.y / zoom.get(),
        )?;
        *self = Self { origin, zoom };
        Ok(())
    }

    /// As células que aparecem, mesmo em parte, num viewport do tamanho dado.
    ///
    /// # Errors
    ///
    /// [`CameraError::World`] quando um canto cai fora do alcance de `i32`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::camera::{Camera, ViewportSize};
    /// use daidalos_core::geometry::{CellCoord, PixelsPerCell, WorldPoint};
    ///
    /// let camera = Camera::new(WorldPoint::new(0.0, 0.0)?, PixelsPerCell::DEFAULT);
    /// let cells = camera.visible_cells(ViewportSize::new(956.0, 718.0)?)?;
    /// assert_eq!(cells.last(), CellCoord::new(13, 10));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn visible_cells(self, size: ViewportSize) -> Result<CellRange, CameraError> {
        let bottom_right = ScreenPoint::new(size.width, size.height)?;
        let first = CellCoord::containing(self.origin)?;
        let last = CellCoord::containing(self.screen_to_world(bottom_right)?)?;
        Ok(CellRange { first, last })
    }
}

mod framing;
mod minimap;

pub use minimap::MinimapFrame;

#[cfg(test)]
mod tests;
