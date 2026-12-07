//! A prévia do traço por cima do grid (nunca no documento): o retângulo ou a
//! elipse tracejados do arraste; o polígono com a linha dos pontos, o
//! tracejado até o cursor, a volta fraca ao primeiro ponto e os quadrados dos
//! vértices; a parede como o polígono, sem a volta; e a cruz do snap no cursor. As cores vêm do `theme.css`
//! (`--color-primary`, `--color-guide`); toda posição de tela sai da
//! [`Camera`].

use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
use dioxus::prelude::*;

use super::ScreenShape;
use super::shape_layer::{polygon_points, screen_shape};
use crate::editor::camera::{Camera, CameraError, ScreenPoint};
use crate::editor::opening_placing::OpeningPreview;

/// Lado do quadrado de um vértice do polígono, em pixels de tela.
const VERTEX_PX: f32 = 8.0;

/// Lado do quadrado do primeiro vértice (clicar nele fecha), em pixels.
const FIRST_VERTEX_PX: f32 = 14.0;

/// Distância do rótulo da largura abaixo do vão, em pixels.
const LABEL_DROP_PX: f32 = 18.0;

/// Meio braço da cruz do snap, em pixels de tela.
const SNAP_CROSS_ARM_PX: f32 = 8.0;

/// O que está sendo traçado, no mundo.
#[derive(Debug, Clone, PartialEq)]
pub enum DraftShape {
    /// Retângulo ou elipse do arraste.
    Outline(ShapeGeometry),
    /// Polígono em traço: os pontos e o cursor (já com snap, se valer).
    Polygon {
        /// Os pontos clicados, na ordem.
        points: Vec<WorldPoint>,
        /// Onde o próximo ponto cairia.
        cursor: Option<WorldPoint>,
    },
    /// Parede em traço: como o polígono, sem a volta ao primeiro ponto
    /// (terminar a deixa aberta).
    Wall {
        /// Os pontos clicados, na ordem.
        points: Vec<WorldPoint>,
        /// Onde o próximo ponto cairia.
        cursor: Option<WorldPoint>,
    },
    /// O vão da porta ou janela, com o rótulo da largura no arraste.
    Opening {
        /// O vão no mundo.
        preview: OpeningPreview,
        /// "2 células", só arrastando.
        label: Option<String>,
    },
}

/// A prévia inteira: a forma em traço e a cruz do snap (só com snap efetivo).
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::viewport::DraftView;
///
/// assert_eq!(DraftView::default().shape, None);
/// ```
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DraftView {
    /// A forma em traço, se há.
    pub shape: Option<DraftShape>,
    /// O ponto do cursor com snap, onde a cruz aparece.
    pub snap_cross: Option<WorldPoint>,
}

/// O polígono em traço na tela: a linha dos pontos (`polyline`), o segmento
/// até o cursor, a volta ao primeiro ponto e os vértices.
#[derive(Debug, Clone, PartialEq)]
struct PolygonDraftSvg {
    path: String,
    to_cursor: Option<(ScreenPoint, ScreenPoint)>,
    back_to_first: Option<(ScreenPoint, ScreenPoint)>,
    vertices: Vec<(ScreenPoint, f32)>,
}

fn polygon_svg(
    camera: Camera,
    points: &[WorldPoint],
    cursor: Option<WorldPoint>,
) -> Result<PolygonDraftSvg, CameraError> {
    let path = match polygon_points(camera, points)? {
        ScreenShape::Polygon { points } => points,
        ScreenShape::Rect { .. } | ScreenShape::Ellipse { .. } => String::new(),
    };
    let screen: Vec<ScreenPoint> = points
        .iter()
        .map(|point| camera.world_to_screen(*point))
        .collect::<Result<_, _>>()?;
    let cursor = cursor.map(|at| camera.world_to_screen(at)).transpose()?;
    let (first, last) = (screen.first().copied(), screen.last().copied());
    let to_cursor = last.zip(cursor);
    let back_to_first = cursor.zip(first).filter(|_| screen.len() >= 2);
    let vertices = screen
        .iter()
        .enumerate()
        .map(|(index, at)| {
            (
                *at,
                if index == 0 {
                    FIRST_VERTEX_PX
                } else {
                    VERTEX_PX
                },
            )
        })
        .collect();
    Ok(PolygonDraftSvg {
        path,
        to_cursor,
        back_to_first,
        vertices,
    })
}

/// A cruz do snap centrada em `at`, 16 px de braço a braço.
fn snap_cross_path(at: ScreenPoint) -> String {
    let arm = SNAP_CROSS_ARM_PX;
    format!(
        "M{:.1} {:.1}h{}M{:.1} {:.1}v{}",
        at.x() - arm,
        at.y(),
        arm * 2.0,
        at.x(),
        at.y() - arm,
        arm * 2.0
    )
}

/// A prévia do traço por cima do grid. Erro da câmera não desenha nada.
#[component]
pub(super) fn DraftOverlay(camera: Camera, draft: DraftView) -> Element {
    let cross = draft
        .snap_cross
        .and_then(|at| camera.world_to_screen(at).ok())
        .map(snap_cross_path);
    rsx! {
        g { class: "draft-overlay",
            match draft.shape {
                Some(DraftShape::Outline(shape)) => rsx! { DraftOutline { camera, shape } },
                Some(DraftShape::Polygon { points, cursor }) => rsx! { DraftPolygon { camera, points, cursor, closes: true } },
                Some(DraftShape::Wall { points, cursor }) => rsx! { DraftPolygon { camera, points, cursor, closes: false } },
                Some(DraftShape::Opening { preview, label }) => rsx! { DraftOpening { camera, preview, label } },
                None => rsx! {},
            }
            if let Some(cross) = cross {
                path { class: "snap-cross", d: cross }
            }
        }
    }
}

/// O retângulo ou a elipse do arraste, tracejado e sem preenchimento.
#[component]
fn DraftOutline(camera: Camera, shape: ShapeGeometry) -> Element {
    let outline = screen_shape(camera, shape.view()).inspect_err(|error| {
        tracing::warn!(%error, "draft outside the representable world");
    });
    match outline {
        Ok(ScreenShape::Rect {
            x,
            y,
            width,
            height,
        }) => rsx! {
            rect { class: "draft-shape", x: "{x}", y: "{y}", width: "{width}", height: "{height}" }
        },
        Ok(ScreenShape::Ellipse { cx, cy, rx, ry }) => rsx! {
            ellipse { class: "draft-shape", cx: "{cx}", cy: "{cy}", rx: "{rx}", ry: "{ry}" }
        },
        Ok(ScreenShape::Polygon { points }) => rsx! {
            polygon { class: "draft-shape", points }
        },
        Err(_) => rsx! {},
    }
}

/// O vão tracejado, girado como o segmento, e o rótulo abaixo dele.
#[component]
fn DraftOpening(camera: Camera, preview: OpeningPreview, label: Option<String>) -> Element {
    let ends = camera
        .world_to_screen(preview.start)
        .and_then(|start| Ok((start, camera.world_to_screen(preview.end)?)));
    let Ok((start, end)) = ends else {
        return rsx! {};
    };
    let (dx, dy) = (end.x() - start.x(), end.y() - start.y());
    let (cx, cy) = (start.x() + dx / 2.0, start.y() + dy / 2.0);
    let length = dx.hypot(dy);
    let height = preview.thickness * camera.zoom().get();
    let turn = format!("rotate({} {cx} {cy})", dy.atan2(dx).to_degrees());
    rsx! {
        rect {
            class: "draft-opening",
            x: "{cx - length / 2.0}",
            y: "{cy - height / 2.0}",
            width: "{length}",
            height: "{height}",
            transform: turn,
        }
        if let Some(label) = label {
            text { class: "draft-label", x: "{cx}", y: "{cy + height / 2.0 + LABEL_DROP_PX}", {label} }
        }
    }
}

/// O polígono em traço: linha, segmento até o cursor, volta ao primeiro e
/// vértices (o primeiro maior).
#[component]
fn DraftPolygon(
    camera: Camera,
    points: Vec<WorldPoint>,
    cursor: Option<WorldPoint>,
    closes: bool,
) -> Element {
    let Ok(svg) = polygon_svg(camera, &points, cursor).inspect_err(|error| {
        tracing::warn!(%error, "polygon draft outside the representable world");
    }) else {
        return rsx! {};
    };
    rsx! {
        polyline { class: "draft-path", points: svg.path }
        if let Some((from, to)) = svg.back_to_first.filter(|_| closes) {
            DraftSegment { class: "draft-closing", from, to }
        }
        if let Some((from, to)) = svg.to_cursor {
            DraftSegment { class: "draft-to-cursor", from, to }
        }
        for (at, side) in svg.vertices {
            rect {
                class: "draft-vertex",
                x: "{at.x() - side / 2.0}",
                y: "{at.y() - side / 2.0}",
                width: "{side}",
                height: "{side}",
            }
        }
    }
}

#[component]
fn DraftSegment(class: &'static str, from: ScreenPoint, to: ScreenPoint) -> Element {
    rsx! {
        line { class, x1: "{from.x()}", y1: "{from.y()}", x2: "{to.x()}", y2: "{to.y()}" }
    }
}

#[cfg(test)]
mod tests {
    use daidalos_core::geometry::{PixelsPerCell, WorldRect};

    use super::*;

    fn point(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).expect("finite")
    }

    /// A 70 px por célula com a origem do mundo em (−1, −1) da tela.
    fn camera() -> Camera {
        Camera::new(point(-1.0, -1.0), PixelsPerCell::DEFAULT)
    }

    fn render(draft: DraftView) -> String {
        let props = DraftOverlayProps {
            camera: camera(),
            draft,
        };
        let mut dom = VirtualDom::new_with_props(DraftOverlay, props);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn polygon_draft() -> DraftView {
        DraftView {
            shape: Some(DraftShape::Polygon {
                points: vec![point(1.0, 8.0), point(5.0, 8.0), point(6.0, 7.5)],
                cursor: Some(point(7.0, 9.0)),
            }),
            snap_cross: Some(point(7.0, 9.0)),
        }
    }

    #[test]
    fn polygon_preview_has_the_line_the_dash_to_the_cursor_and_the_big_first_vertex() {
        let html = render(polygon_draft());
        assert!(
            html.contains(
                "<polyline class=\"draft-path\" points=\"140.0,630.0 420.0,630.0 490.0,595.0\""
            ),
            "{html}"
        );
        assert!(
            html.contains("class=\"draft-to-cursor\" x1=\"490\" y1=\"595\" x2=\"560\" y2=\"700\""),
            "{html}"
        );
        assert!(
            html.contains("class=\"draft-closing\" x1=\"560\" y1=\"700\" x2=\"140\" y2=\"630\""),
            "{html}"
        );
        assert!(
            html.contains("class=\"draft-vertex\" x=\"133\" y=\"623\" width=\"14\" height=\"14\""),
            "{html}"
        );
        assert_eq!(
            html.matches("width=\"8\" height=\"8\"").count(),
            2,
            "{html}"
        );
    }

    #[test]
    fn wall_preview_has_no_closing_line() {
        let draft = DraftView {
            shape: Some(DraftShape::Wall {
                points: vec![point(1.0, 1.0), point(3.0, 1.0)],
                cursor: Some(point(3.0, 3.0)),
            }),
            snap_cross: None,
        };
        let html = render(draft);
        assert!(html.contains("draft-to-cursor"), "{html}");
        assert!(!html.contains("draft-closing"), "{html}");
    }

    #[test]
    fn snap_cross_sits_on_the_cursor() {
        let html = render(polygon_draft());
        assert!(
            html.contains("class=\"snap-cross\" d=\"M552.0 700.0h16M560.0 692.0v16\""),
            "{html}"
        );
    }

    #[test]
    fn without_snap_there_is_no_cross() {
        let draft = DraftView {
            snap_cross: None,
            ..polygon_draft()
        };
        assert!(!render(draft).contains("snap-cross"));
    }

    #[test]
    fn single_point_has_no_closing_line() {
        let draft = DraftView {
            shape: Some(DraftShape::Polygon {
                points: vec![point(1.0, 1.0)],
                cursor: Some(point(3.0, 1.0)),
            }),
            snap_cross: None,
        };
        let html = render(draft);
        assert!(html.contains("draft-to-cursor"), "{html}");
        assert!(!html.contains("draft-closing"), "{html}");
    }

    #[test]
    fn rectangle_preview_is_a_dashed_box() {
        let bounds = WorldRect::from_corners(point(1.0, 1.0), point(9.0, 7.0));
        let draft = DraftView {
            shape: Some(DraftShape::Outline(
                ShapeGeometry::rect(bounds).expect("valid"),
            )),
            snap_cross: None,
        };
        let html = render(draft);
        assert!(
            html.contains(
                "<rect class=\"draft-shape\" x=\"140\" y=\"140\" width=\"560\" height=\"420\""
            ),
            "{html}"
        );
    }

    #[test]
    fn ellipse_preview_uses_the_ellipse_element() {
        let well = ShapeGeometry::ellipse(point(5.0, 4.0), 1.5, 1.0).expect("valid");
        let draft = DraftView {
            shape: Some(DraftShape::Outline(well)),
            snap_cross: None,
        };
        let html = render(draft);
        assert!(
            html.contains(
                "<ellipse class=\"draft-shape\" cx=\"420\" cy=\"350\" rx=\"105\" ry=\"70\""
            ),
            "{html}"
        );
    }

    #[test]
    fn empty_draft_draws_only_the_group() {
        assert_eq!(
            render(DraftView::default()),
            "<g class=\"draft-overlay\"></g>"
        );
    }
}
