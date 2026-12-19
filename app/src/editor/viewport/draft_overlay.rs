//! A prévia do traço por cima do grid (nunca no documento): o retângulo ou a
//! elipse tracejados do arraste; o polígono com a linha dos pontos, o
//! tracejado até o cursor, a volta fraca ao primeiro ponto e os quadrados dos
//! vértices; a parede como o polígono, sem a volta; e a cruz do snap no cursor; o próximo
//! objeto, a 50 %; o círculo da dispersão e os objetos do arraste; o cursor
//! do pincel, da borracha e da célula. As cores vêm do `theme.css`
//! (`--color-primary`, `--color-guide`); toda posição de tela sai da
//! [`Camera`].

use std::sync::Arc;

use daidalos_core::document::{BrushWidth, PlacedObject, PointLight};
use daidalos_core::geometry::{ShapeGeometry, WorldPoint, WorldRect};
use dioxus::prelude::*;

use super::ScreenShape;
use super::light_markers::MARKER_RADIUS_PX;
use super::object_layer::{
    ObjectDataCache, ObjectDefs, ObjectImage, ObjectImageDef, ObjectSvg, TintFilter, TintFilterDef,
    object_svg,
};
use super::shape_layer::{polygon_points, screen_shape};
use crate::editor::camera::{Camera, CameraError, ScreenPoint};
use crate::editor::opening_placing::OpeningPreview;
use crate::services::ObjectStore;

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
    /// O cursor do pincel e da borracha: o círculo da largura.
    BrushCursor {
        /// Onde o cursor está.
        center: WorldPoint,
        /// A largura da ferramenta.
        width: BrushWidth,
    },
    /// O cursor da célula: o quadrado das células que o clique pintaria.
    CellCursor(WorldRect),
    /// O próximo objeto da ferramenta Objeto, sob o cursor.
    Object(PlacedObject),
    /// A próxima luz da ferramenta Luz: o centro e o círculo do raio.
    Light(PointLight),
    /// A dispersão: o círculo do pincel e o que o arraste vai criar.
    Scatter {
        /// O cursor; sem ele, sem círculo.
        center: Option<WorldPoint>,
        /// Raio do pincel, em células.
        radius: f32,
        /// Os objetos do arraste em curso.
        objects: Vec<PlacedObject>,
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
                Some(DraftShape::BrushCursor { center, width }) => rsx! { DraftBrushCursor { camera, center, width } },
                Some(DraftShape::CellCursor(cells)) => rsx! { DraftCellCursor { camera, cells } },
                Some(DraftShape::Object(object)) => rsx! { DraftObject { camera, object } },
                Some(DraftShape::Light(light)) => rsx! { DraftLight { camera, light } },
                Some(DraftShape::Scatter { center, radius, objects }) => rsx! {
                    DraftScatter { camera, center, radius, objects }
                },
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

/// O círculo do pincel e da borracha, do tamanho do traço que sairia.
#[component]
fn DraftBrushCursor(camera: Camera, center: WorldPoint, width: BrushWidth) -> Element {
    let Ok(at) = camera.world_to_screen(center) else {
        return rsx! {};
    };
    let reach = width.get() / 2.0 * camera.zoom().get();
    rsx! {
        circle { class: "draft-brush", cx: "{at.x()}", cy: "{at.y()}", r: "{reach}" }
    }
}

/// O quadrado das células sob o cursor da ferramenta Célula.
#[component]
fn DraftCellCursor(camera: Camera, cells: WorldRect) -> Element {
    let ends = camera
        .world_to_screen(cells.min())
        .and_then(|min| Ok((min, camera.world_to_screen(cells.max())?)));
    let Ok((min, max)) = ends else {
        return rsx! {};
    };
    rsx! {
        rect { class: "draft-brush", x: "{min.x()}", y: "{min.y()}", width: "{max.x() - min.x()}", height: "{max.y() - min.y()}" }
    }
}

/// O próximo objeto a 50 %, desenhado como o colocado. A imagem vai direto no
/// elemento: um id no `<defs>` repetiria o do mapa.
#[component]
fn DraftObject(camera: Camera, object: PlacedObject) -> Element {
    let store = use_hook(try_consume_context::<Arc<dyn ObjectStore>>);
    let cache = use_hook(ObjectDataCache::default);
    let mut defs = ObjectDefs::new(store.as_deref(), &cache);
    let Ok(ObjectSvg::Placed {
        transform, filter, ..
    }) = object_svg(camera, &object, &mut defs)
    else {
        return rsx! {};
    };
    let (mut images, mut filters) = defs.into_parts();
    let Some(image) = images.pop() else {
        return rsx! {};
    };
    prefix_filters(&mut filters);
    let href = image.href.to_string();
    rsx! {
        if !filters.is_empty() {
            defs {
                for filter in filters {
                    TintFilterDef { key: "{filter.id}", filter }
                }
            }
        }
        image {
            class: "draft-object",
            href,
            width: "1",
            height: "1",
            "preserveAspectRatio": "none",
            transform,
            "filter": filter.map(|filter| draft_url(&filter)),
            opacity: "0.5",
        }
    }
}

/// O centro e o alcance da próxima luz, no ponto onde o clique a poria.
#[component]
fn DraftLight(camera: Camera, light: PointLight) -> Element {
    let Ok(at) = camera.world_to_screen(light.position) else {
        return rsx! {};
    };
    let reach = light.source.radius.get() * camera.zoom().get();
    rsx! {
        circle { class: "draft-light-radius", cx: "{at.x()}", cy: "{at.y()}", r: "{reach}" }
        circle { class: "draft-light-center", cx: "{at.x()}", cy: "{at.y()}", r: "{MARKER_RADIUS_PX}" }
    }
}

fn draft_url(filter: &str) -> String {
    format!("url(#draft-{filter})")
}

fn prefix_filters(filters: &mut [TintFilter]) {
    for filter in filters {
        filter.id = format!("draft-{}", filter.id);
    }
}

/// Um `<use>` da prévia.
struct DraftUse {
    href: String,
    transform: String,
    filter: Option<String>,
}

/// Os `<use>` da prévia e as definições que eles pedem, com ids próprios para
/// não repetir os do mapa. Imagem ausente fica fora da prévia.
fn scattered_uses(
    camera: Camera,
    objects: &[PlacedObject],
    mut defs: ObjectDefs<'_>,
) -> (Vec<ObjectImage>, Vec<TintFilter>, Vec<DraftUse>) {
    let uses = objects
        .iter()
        .filter_map(|object| match object_svg(camera, object, &mut defs) {
            Ok(ObjectSvg::Placed {
                image,
                transform,
                filter,
                ..
            }) => Some(DraftUse {
                href: format!("#draft-{image}"),
                transform,
                filter: filter.map(|filter| draft_url(&filter)),
            }),
            _ => None,
        })
        .collect();
    let (mut images, mut filters) = defs.into_parts();
    for image in &mut images {
        image.id = format!("draft-{}", image.id);
    }
    prefix_filters(&mut filters);
    (images, filters, uses)
}

#[component]
fn DraftScatter(
    camera: Camera,
    center: Option<WorldPoint>,
    radius: f32,
    objects: Vec<PlacedObject>,
) -> Element {
    let store = use_hook(try_consume_context::<Arc<dyn ObjectStore>>);
    let cache = use_hook(ObjectDataCache::default);
    let defs = ObjectDefs::new(store.as_deref(), &cache);
    let (images, filters, uses) = scattered_uses(camera, &objects, defs);
    let brush = center.and_then(|at| camera.world_to_screen(at).ok());
    let reach = radius * camera.zoom().get();
    rsx! {
        defs {
            for image in images {
                ObjectImageDef { key: "{image.id}", image }
            }
            for filter in filters {
                TintFilterDef { key: "{filter.id}", filter }
            }
        }
        g { class: "draft-scatter", opacity: "0.5",
            for (index, DraftUse { href, transform, filter }) in uses.into_iter().enumerate() {
                r#use { key: "{index}", href, transform, "filter": filter }
            }
        }
        if let Some(at) = brush {
            circle { class: "draft-brush", cx: "{at.x()}", cy: "{at.y()}", r: "{reach}" }
        }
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
mod tests;
