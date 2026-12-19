//! O estado da vista do viewport (câmera, tamanho, pan e cursor), a aparência
//! do mapa e os auxiliares dos eventos do ponteiro.

use daidalos_core::document::{Color, GridSettings, MAP_BACKGROUND_DEFAULT, MapDocument};
use daidalos_core::geometry::{CellCoord, PixelsPerCell, WorldPoint, WorldRect};
use dioxus::prelude::*;

use crate::editor::camera::{Camera, ScreenPoint, ViewportSize};
use crate::editor::navigation_keys::NavigationAction;
use crate::editor::pan_gesture::{PanGesture, wheel_zoom_factor};
use crate::editor::viewport::{cell_under, screen_point_from, viewport_size_from};
use crate::launch_options::SceneMode;

/// O que o viewport desenha em volta das camadas: o fundo e o grid do documento;
/// sem documento (a cena de carga), os padrões do core.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct MapLook {
    pub(super) grid: GridSettings,
    pub(super) background: Color,
}

impl MapLook {
    pub(super) fn of(document: Option<&MapDocument>) -> Self {
        match document {
            Some(document) => Self {
                grid: document.grid(),
                background: document.background(),
            },
            None => Self {
                grid: GridSettings::default(),
                background: MAP_BACKGROUND_DEFAULT,
            },
        }
    }
}

/// O estado da vista do viewport. Os sinais são `Copy`: os handlers levam a
/// struct inteira.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct ViewState {
    pub(super) camera: Signal<Camera>,
    pub(super) size: Signal<ViewportSize>,
    pub(super) pan: Signal<PanGesture>,
    pub(super) cursor: Signal<Option<CellCoord>>,
}

impl ViewState {
    pub(super) fn use_new(mode: SceneMode) -> Self {
        Self {
            camera: use_signal(move || start_camera(mode)),
            size: use_signal(empty_viewport),
            pan: use_signal(PanGesture::default),
            cursor: use_signal(|| None),
        }
    }

    /// O cursor foi a `at`: arrasta a vista, se há arraste, e anota a célula.
    pub(super) fn track_cursor(mut self, at: ScreenPoint) {
        let moved = self.pan.write().move_to(at);
        match moved {
            Ok(Some(delta)) => warn_on_error(self.camera.write().pan_by(delta)),
            Ok(None) => {}
            Err(error) => tracing::warn!(%error, "pan delta out of range"),
        }
        self.cursor.set(cell_under((self.camera)(), at).ok());
    }

    pub(super) fn zoom_wheel(mut self, at: ScreenPoint, delta_y: f32) {
        let factor = wheel_zoom_factor(delta_y);
        warn_on_error(self.camera.write().zoom_at(at, factor));
        self.cursor.set(cell_under((self.camera)(), at).ok());
    }

    /// Aplica a navegação do teclado ou do rodapé; `content` é a caixa das
    /// formas visíveis, para o "Enquadrar tudo".
    pub(super) fn navigate(mut self, action: NavigationAction, content: Option<WorldRect>) {
        let moved = action.applied_to((self.camera)(), (self.size)(), content);
        match moved {
            Ok(camera) => self.camera.set(camera),
            Err(error) => tracing::warn!(%error, ?action, "camera kept as it was"),
        }
    }

    pub(super) fn resize(mut self, width: f64, height: f64) {
        match viewport_size_from(width, height) {
            Ok(size) => self.size.set(size),
            Err(error) => tracing::warn!(%error, "viewport size refused"),
        }
    }

    /// Classe do viewport: a mão aberta com o espaço ou a ferramenta Mão
    /// (`hand_tool`), fechada no arraste.
    pub(super) fn viewport_class(self, hand_tool: bool) -> &'static str {
        let pan = (self.pan)();
        if pan.is_dragging() {
            return "editor-viewport editor-viewport--panning";
        }
        if pan.is_space_held() || hand_tool {
            return "editor-viewport editor-viewport--pan-ready";
        }
        "editor-viewport"
    }
}

/// A câmera ao abrir: a origem no canto a 100 %; na cena de carga, 25 %
/// com uma célula de margem (a tela `#moldura-carga`).
pub(super) fn start_camera(mode: SceneMode) -> Camera {
    let (corner, zoom) = match mode {
        SceneMode::Normal => (0.0, PixelsPerCell::DEFAULT.get()),
        SceneMode::Stress => (-1.0, STRESS_START_ZOOM),
    };
    #[expect(clippy::expect_used, reason = "literais finitos e na faixa de zoom")]
    let camera = Camera::new(
        WorldPoint::new(corner, corner).expect("literal corner is finite"),
        PixelsPerCell::new(zoom).expect("literal zoom is in 10..=400"),
    );
    camera
}

/// 25 % de 70 px por célula.
const STRESS_START_ZOOM: f32 = 17.5;

pub(super) fn empty_viewport() -> ViewportSize {
    #[expect(clippy::expect_used, reason = "0 x 0 é um viewport válido")]
    let size = ViewportSize::new(0.0, 0.0).expect("0x0 is a valid viewport");
    size
}

pub(super) fn warn_on_error<E: std::fmt::Display>(result: Result<(), E>) {
    if let Err(error) = result {
        tracing::warn!(%error, "camera kept as it was");
    }
}

/// O ponto do evento no viewport. O SVG não recebe ponteiro (`theme.css`),
/// então as coordenadas do elemento são sempre as do `main`.
pub(super) fn pointer_at(event: &impl InteractionElementOffset) -> Option<ScreenPoint> {
    let point = event.element_coordinates();
    screen_point_from(point.x, point.y)
        .inspect_err(|error| tracing::warn!(%error, "pointer outside the screen"))
        .ok()
}
