//! A seleção por cima do grid: a caixa da seleção (a união das caixas das
//! formas selecionadas) tracejada com 8 alças quadradas, e a caixa de
//! seleção em arraste. As cores vêm do `theme.css` (`--color-selection`,
//! `--color-card`); toda posição de tela sai da [`Camera`].

use daidalos_core::geometry::{WorldPoint, WorldRect};
use dioxus::prelude::*;

use crate::editor::camera::{Camera, CameraError, ScreenPoint};
use crate::editor::object_selection::ScreenFrame;
use crate::editor::selection_gesture::SelectionHandle;

/// Lado de uma alça da caixa da seleção, em pixels de tela.
const HANDLE_PX: f32 = 8.0;

/// Lado da caixa em volta do marcador de uma luz selecionada, em pixels de tela.
const LIGHT_BOX_PX: f32 = 28.0;

/// Lado da moldura em volta do pino de uma nota selecionada, em pixels de tela.
const NOTE_FRAME_PX: f32 = 40.0;

/// O que a seleção mostra no viewport, no mundo.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::viewport::SelectionView;
///
/// assert_eq!(SelectionView::default().bounds, None);
/// ```
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SelectionView {
    /// A caixa da seleção (com a prévia de mover/redimensionar), se há.
    pub bounds: Option<WorldRect>,
    /// A caixa de seleção em arraste, se há.
    pub marquee: Option<WorldRect>,
    /// A caixa tem as 8 alças (formas; paredes não se redimensionam).
    pub resizable: bool,
    /// Os vértices da parede com alças.
    pub vertices: Vec<WorldPoint>,
    /// Os meios dos segmentos dela.
    pub midpoints: Vec<WorldPoint>,
    /// O vértice clicado.
    pub picked: Option<usize>,
    /// As pontas da abertura selecionada.
    pub ends: Vec<WorldPoint>,
    /// Os cantos da caixa de objetos (girada com um só), com 4 alças e a
    /// redonda para fora do lado de cima; no lugar de `bounds`.
    pub object_frame: Option<[WorldPoint; 4]>,
    /// As luzes selecionadas: onde estão e o raio, em células.
    pub lights: Vec<(WorldPoint, f32)>,
    /// O pino da nota selecionada.
    pub note: Option<WorldPoint>,
}

/// Uma caixa já na tela.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ScreenBox {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

fn screen_box(camera: Camera, area: WorldRect) -> Result<ScreenBox, CameraError> {
    let min = camera.world_to_screen(area.min())?;
    let max = camera.world_to_screen(area.max())?;
    Ok(ScreenBox {
        x: min.x(),
        y: min.y(),
        width: max.x() - min.x(),
        height: max.y() - min.y(),
    })
}

/// O centro de cada alça na tela, no sentido horário.
fn handle_centers(camera: Camera, bounds: WorldRect) -> Result<Vec<ScreenPoint>, CameraError> {
    SelectionHandle::ALL
        .iter()
        .map(|handle| camera.world_to_screen(handle.position(bounds)?))
        .collect()
}

#[component]
fn ObjectFrame(frame: ScreenFrame) -> Element {
    let points = frame.corners.map(|(x, y)| format!("{x},{y}")).join(" ");
    let ((top_x, top_y), (x, y)) = (frame.top, frame.knob);
    let half = HANDLE_PX / 2.0;
    rsx! {
        polygon { class: "selection-box", points }
        line { class: "rotate-stem", x1: "{top_x}", y1: "{top_y}", x2: "{x}", y2: "{y}" }
        circle { class: "rotate-handle", cx: "{x}", cy: "{y}", r: "5" }
        for (cx, cy) in frame.corners {
            rect {
                class: "selection-handle",
                x: "{cx - half}",
                y: "{cy - half}",
                width: "{HANDLE_PX}",
                height: "{HANDLE_PX}",
            }
        }
    }
}

/// A caixa em volta do marcador e o alcance de uma luz selecionada.
#[component]
fn LightFrame(x: f32, y: f32, radius: f32) -> Element {
    let half = LIGHT_BOX_PX / 2.0;
    rsx! {
        circle { class: "selection-radius", cx: "{x}", cy: "{y}", r: "{radius}" }
        rect {
            class: "selection-box",
            x: "{x - half}",
            y: "{y - half}",
            width: "{LIGHT_BOX_PX}",
            height: "{LIGHT_BOX_PX}",
        }
    }
}

/// A seleção por cima do grid. Erro da câmera não desenha a parte.
#[component]
pub(super) fn SelectionOverlay(camera: Camera, selection: SelectionView) -> Element {
    let warn = |error: &CameraError| tracing::warn!(%error, "selection outside the world");
    let frame = selection
        .bounds
        .and_then(|bounds| screen_box(camera, bounds).inspect_err(warn).ok());
    let handles = selection
        .bounds
        .filter(|_| selection.resizable)
        .and_then(|bounds| handle_centers(camera, bounds).inspect_err(warn).ok())
        .unwrap_or_default();
    let marquee = selection
        .marquee
        .and_then(|area| screen_box(camera, area).inspect_err(warn).ok());
    let object_frame = selection
        .object_frame
        .and_then(|corners| ScreenFrame::of(camera, corners));
    let half = HANDLE_PX / 2.0;
    let on_screen = |points: &[WorldPoint]| -> Vec<ScreenPoint> {
        let found = points.iter().map(|point| camera.world_to_screen(*point));
        found.filter_map(|at| at.inspect_err(warn).ok()).collect()
    };
    let vertices = on_screen(&selection.vertices);
    let midpoints = on_screen(&selection.midpoints);
    let ends = on_screen(&selection.ends);
    let note = selection
        .note
        .and_then(|at| camera.world_to_screen(at).inspect_err(warn).ok());
    let zoom = camera.zoom().get();
    let lights: Vec<(f32, f32, f32)> = (selection.lights.iter())
        .filter_map(|&(at, radius)| {
            let at = camera.world_to_screen(at).inspect_err(warn).ok()?;
            Some((at.x(), at.y(), radius * zoom))
        })
        .collect();
    rsx! {
        g { class: "selection-overlay",
            if let Some(frame) = frame {
                BoxRect { class: "selection-box", frame }
            }
            if let Some(frame) = object_frame {
                ObjectFrame { frame }
            }
            if let Some(at) = note {
                rect {
                    class: "note-selection",
                    x: "{at.x() - NOTE_FRAME_PX / 2.0}",
                    y: "{at.y() - NOTE_FRAME_PX / 2.0}",
                    width: "{NOTE_FRAME_PX}",
                    height: "{NOTE_FRAME_PX}",
                }
            }
            for (index, (x, y, radius)) in lights.into_iter().enumerate() {
                LightFrame { key: "{index}", x, y, radius }
            }
            for at in handles {
                rect {
                    class: "selection-handle",
                    x: "{at.x() - half}",
                    y: "{at.y() - half}",
                    width: "{HANDLE_PX}",
                    height: "{HANDLE_PX}",
                }
            }
            for at in midpoints {
                circle { class: "midpoint-handle", cx: "{at.x()}", cy: "{at.y()}", r: "3.5" }
            }
            for (index, at) in vertices.into_iter().enumerate() {
                rect {
                    class: if selection.picked == Some(index) { "vertex-handle vertex-handle--picked" } else { "vertex-handle" },
                    x: "{at.x() - half}",
                    y: "{at.y() - half}",
                    width: "{HANDLE_PX}",
                    height: "{HANDLE_PX}",
                }
            }
            for at in ends {
                rect {
                    class: "opening-handle",
                    x: "{at.x() - half}",
                    y: "{at.y() - half}",
                    width: "{HANDLE_PX}",
                    height: "{HANDLE_PX}",
                }
            }
            if let Some(frame) = marquee {
                BoxRect { class: "selection-marquee", frame }
            }
        }
    }
}

#[component]
fn BoxRect(class: &'static str, frame: ScreenBox) -> Element {
    let ScreenBox {
        x,
        y,
        width,
        height,
    } = frame;
    rsx! {
        rect { class, x: "{x}", y: "{y}", width: "{width}", height: "{height}" }
    }
}

#[cfg(test)]
mod tests {
    use daidalos_core::geometry::{PixelsPerCell, WorldPoint};

    use super::*;

    fn point(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).expect("finite")
    }

    fn render(selection: SelectionView) -> String {
        let camera = Camera::new(point(-1.0, -1.0), PixelsPerCell::DEFAULT);
        let props = SelectionOverlayProps { camera, selection };
        let mut dom = VirtualDom::new_with_props(SelectionOverlay, props);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn selection_box_and_its_8_handles_follow_the_camera() {
        let bounds = WorldRect::from_corners(point(1.0, 1.0), point(12.5, 7.0));
        let html = render(SelectionView {
            bounds: Some(bounds),
            marquee: None,
            resizable: true,
            ..SelectionView::default()
        });
        assert!(
            html.contains(
                "<rect class=\"selection-box\" x=\"140\" y=\"140\" width=\"805\" height=\"420\""
            ),
            "{html}"
        );
        assert_eq!(
            html.matches("class=\"selection-handle\"").count(),
            8,
            "{html}"
        );
        assert_eq!(
            html.matches("width=\"8\" height=\"8\"").count(),
            8,
            "{html}"
        );
        // A alça do canto inferior direito, centrada em (945, 560).
        assert!(html.contains("x=\"941\" y=\"556\""), "{html}");
        assert!(!html.contains("selection-marquee"), "{html}");
    }

    #[test]
    fn marquee_is_drawn_without_handles() {
        let area = WorldRect::from_corners(point(0.0, 0.0), point(2.0, 2.0));
        let html = render(SelectionView {
            bounds: None,
            marquee: Some(area),
            resizable: true,
            ..SelectionView::default()
        });
        assert!(
            html.contains(
                "<rect class=\"selection-marquee\" x=\"70\" y=\"70\" width=\"140\" height=\"140\""
            ),
            "{html}"
        );
        assert!(!html.contains("selection-handle"), "{html}");
    }

    #[test]
    fn a_selected_light_gets_a_box_and_its_radius_following_the_camera() {
        let html = render(SelectionView {
            lights: vec![(point(1.0, 1.0), 2.0)],
            ..SelectionView::default()
        });
        assert!(
            html.contains("class=\"selection-radius\" cx=\"140\" cy=\"140\" r=\"140\""),
            "{html}"
        );
        assert!(
            html.contains("class=\"selection-box\" x=\"126\" y=\"126\" width=\"28\" height=\"28\""),
            "{html}"
        );
    }

    #[test]
    fn a_selected_note_gets_a_dashed_frame_of_fixed_size_around_its_pin() {
        let html = render(SelectionView {
            note: Some(point(1.0, 1.0)),
            ..SelectionView::default()
        });
        assert!(
            html.contains(
                "<rect class=\"note-selection\" x=\"120\" y=\"120\" width=\"40\" height=\"40\""
            ),
            "{html}"
        );
    }

    #[test]
    fn nothing_selected_draws_only_the_group() {
        assert_eq!(
            render(SelectionView::default()),
            "<g class=\"selection-overlay\"></g>"
        );
    }
}
