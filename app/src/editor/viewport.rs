//! O viewport do editor em SVG: o fundo do mapa, o grid só nas células
//! visíveis (um `<path>` só), as camadas do documento e a cena de carga
//! (quando ligada), com o mesmo culling, a cruz de origem e, por cima, a
//! seleção e a prévia do traço. Toda posição de tela sai da [`Camera`]; aqui
//! só se escreve o caminho.

use std::fmt::Write as _;
use std::iter::successors;
use std::rc::Rc;

use daidalos_core::document::{
    Color, GridLineStyle, GridSettings, MAP_BACKGROUND_DEFAULT, MapDocument,
};
use daidalos_core::geometry::{CellCoord, WorldPoint};
use dioxus::html::geometry::WheelDelta;
use dioxus::prelude::*;

use crate::editor::camera::{Camera, CameraError, ScreenPoint, ViewportSize};
use crate::editor::export_area_gesture::ExportAreaDraft;
use crate::editor::stress_scene::StressScene;

mod area_outlines;
mod draft_overlay;
mod export_area_outline;
mod light_markers;
mod lighting_layer;
mod note_pins;
mod object_layer;
mod paint_marks;
mod paint_masks;
mod pending_paint;
mod selection_overlay;
mod shape_layer;
mod stress_layer;
mod texture_defs;
mod wall_layer;

use area_outlines::AreaOutlines;
use draft_overlay::DraftOverlay;
pub use draft_overlay::{DraftShape, DraftView};
use export_area_outline::ExportAreaOutline;
use light_markers::LightMarkers;
use lighting_layer::LightingLayer;
use note_pins::NotePins;
pub use paint_marks::ItemOutline;
pub use paint_masks::{MaskStroke, MaskSvg, ScreenBox};
pub use pending_paint::PendingPaint;
use selection_overlay::SelectionOverlay;
pub use selection_overlay::SelectionView;
use shape_layer::MapLayers;
pub use shape_layer::{LayerSvg, ScreenShape, ShapeSvg, SvgStroke, layer_shapes};
use stress_layer::StressLayer;
pub use stress_layer::{visible_objects, wall_path, wall_stroke_width};
pub use texture_defs::{PaintSvg, PatternSvg, TextureDataCache, TextureDefs};
pub use wall_layer::{OpeningSvg, SliceSvg, WallLayerSvg, WallSvg, wall_layer};

/// Espessura mínima da linha do grid na tela: abaixo disso ela some.
const MIN_GRID_STROKE_PX: f32 = 0.5;

/// Meio braço da cruz de origem, em pixels de tela (não escala com o zoom).
const ORIGIN_CROSS_ARM_PX: f32 = 7.0;

/// Pixels de um giro de roda medido em linhas e em páginas.
const WHEEL_LINE_PX: f64 = 40.0;
const WHEEL_PAGE_PX: f64 = 800.0;

/// O caminho SVG do grid: uma linha por borda de célula visível, de ponta a
/// ponta das células visíveis. Grid invisível → caminho vazio.
///
/// # Errors
///
/// [`CameraError::World`] quando a borda visível sai do mundo representável.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::camera::{Camera, ViewportSize};
/// use daidalos_app::editor::viewport::grid_path;
/// use daidalos_core::document::GridSettings;
/// use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
///
/// let camera = Camera::new(WorldPoint::new(0.0, 0.0)?, PixelsPerCell::DEFAULT);
/// let path = grid_path(camera, ViewportSize::new(140.0, 70.0)?, GridSettings::default())?;
/// assert_eq!(
///     path,
///     "M0.0 0.0V140.0M70.0 0.0V140.0M140.0 0.0V140.0M0.0 0.0H210.0M0.0 70.0H210.0"
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn grid_path(
    camera: Camera,
    size: ViewportSize,
    grid: GridSettings,
) -> Result<String, CameraError> {
    if !grid.visible {
        return Ok(String::new());
    }
    let cells = camera.visible_cells(size)?;
    let columns = cell_edges(camera.origin().x(), cells.first().x(), cells.last().x());
    let rows = cell_edges(camera.origin().y(), cells.first().y(), cells.last().y());
    let mut path = String::new();
    for &x in &columns.inner {
        let top = camera.world_to_screen(WorldPoint::new(x, rows.start)?)?;
        let bottom = camera.world_to_screen(WorldPoint::new(x, rows.end)?)?;
        push_line(&mut path, top, 'V', bottom.y());
    }
    for &y in &rows.inner {
        let left = camera.world_to_screen(WorldPoint::new(columns.start, y)?)?;
        let right = camera.world_to_screen(WorldPoint::new(columns.end, y)?)?;
        push_line(&mut path, left, 'H', right.x());
    }
    Ok(path)
}

/// As bordas de célula de um eixo: as internas (as que aparecem, da borda
/// da origem em diante) e as duas pontas das células visíveis.
struct CellEdges {
    inner: Vec<f32>,
    start: f32,
    end: f32,
}

/// Bordas de `first..=last`. A borda esquerda da primeira célula só entra
/// quando cai exatamente na origem (ela fica fora da tela, senão).
fn cell_edges(origin: f32, first: i32, last: i32) -> CellEdges {
    let start = origin.floor();
    let count = usize::try_from(last.saturating_sub(first)).unwrap_or(0);
    // Acumular em f32 evita o `as` de i32 → f32: a borda já é inteira.
    let edges = successors(Some(start), |edge| Some(edge + 1.0)).take(count + 2);
    let all: Vec<f32> = edges.collect();
    let end = all.last().copied().unwrap_or(start);
    let skip = usize::from(start < origin);
    let inner = all[skip..all.len().saturating_sub(1)].to_vec();
    CellEdges { inner, start, end }
}

fn push_line(path: &mut String, from: ScreenPoint, direction: char, to: f32) {
    // Escrever numa String não falha.
    let _ = write!(path, "M{:.1} {:.1}{direction}{to:.1}", from.x(), from.y());
}

/// Espessura da linha do grid em pixels: a espessura em células vezes o
/// zoom, com mínimo de 0,5 px.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::camera::Camera;
/// use daidalos_app::editor::viewport::grid_stroke_width;
/// use daidalos_core::document::GridSettings;
/// use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
///
/// let camera = Camera::new(WorldPoint::new(0.0, 0.0)?, PixelsPerCell::DEFAULT);
/// assert!((grid_stroke_width(camera, GridSettings::default()) - 1.4).abs() < 1e-5);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn grid_stroke_width(camera: Camera, grid: GridSettings) -> f32 {
    (grid.thickness.get() * camera.zoom().get()).max(MIN_GRID_STROKE_PX)
}

/// A cruz que marca a origem do mundo, 14 px de braço a braço.
///
/// # Errors
///
/// [`CameraError::World`] quando a origem cai fora da tela representável.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::camera::Camera;
/// use daidalos_app::editor::viewport::origin_cross_path;
/// use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
///
/// let camera = Camera::new(WorldPoint::new(-1.0, -1.0)?, PixelsPerCell::DEFAULT);
/// assert_eq!(origin_cross_path(camera)?, "M63.0 70.0h14M70.0 63.0v14");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn origin_cross_path(camera: Camera) -> Result<String, CameraError> {
    let center = camera.world_to_screen(WorldPoint::new(0.0, 0.0)?)?;
    let arm = ORIGIN_CROSS_ARM_PX;
    Ok(format!(
        "M{:.1} {:.1}h14M{:.1} {:.1}v14",
        center.x() - arm,
        center.y(),
        center.x(),
        center.y() - arm
    ))
}

/// A célula do mundo sob o ponto da tela (o rodapé).
///
/// # Errors
///
/// [`CameraError::World`] quando o ponto cai fora do alcance de `i32`.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::camera::{Camera, ScreenPoint};
/// use daidalos_app::editor::viewport::cell_under;
/// use daidalos_core::geometry::{CellCoord, PixelsPerCell, WorldPoint};
///
/// let camera = Camera::new(WorldPoint::new(-5.0, 6.0)?, PixelsPerCell::DEFAULT);
/// assert_eq!(cell_under(camera, ScreenPoint::new(80.0, 75.0)?)?, CellCoord::new(-4, 7));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn cell_under(camera: Camera, point: ScreenPoint) -> Result<CellCoord, CameraError> {
    Ok(CellCoord::containing(camera.screen_to_world(point)?)?)
}

/// Ponto da tela a partir das coordenadas `f64` do evento do Dioxus.
///
/// # Errors
///
/// [`CameraError::NonFiniteScreen`] quando a coordenada não cabe em `f32`.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::viewport::screen_point_from;
///
/// assert_eq!(screen_point_from(12.5, -3.0)?.x(), 12.5);
/// assert!(screen_point_from(f64::MAX, 0.0).is_err());
/// # Ok::<(), daidalos_app::editor::camera::CameraError>(())
/// ```
pub fn screen_point_from(x: f64, y: f64) -> Result<ScreenPoint, CameraError> {
    ScreenPoint::new(narrow_to_f32(x), narrow_to_f32(y))
}

/// Tamanho do viewport a partir do `f64` do `onresize`.
///
/// # Errors
///
/// [`CameraError::InvalidViewport`] com lado negativo ou que não cabe em `f32`.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::viewport::viewport_size_from;
///
/// assert!(viewport_size_from(956.0, 718.0).is_ok());
/// assert!(viewport_size_from(-1.0, 718.0).is_err());
/// ```
pub fn viewport_size_from(width: f64, height: f64) -> Result<ViewportSize, CameraError> {
    ViewportSize::new(narrow_to_f32(width), narrow_to_f32(height))
}

/// O giro vertical da roda em pixels, qualquer que seja a unidade do evento.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::viewport::wheel_pixels;
/// use dioxus::html::geometry::WheelDelta;
///
/// assert_eq!(wheel_pixels(WheelDelta::pixels(0.0, -100.0, 0.0)), -100.0);
/// assert_eq!(wheel_pixels(WheelDelta::lines(0.0, 3.0, 0.0)), 120.0);
/// ```
#[must_use]
pub fn wheel_pixels(delta: WheelDelta) -> f32 {
    let pixels = match delta {
        WheelDelta::Pixels(vector) => vector.y,
        WheelDelta::Lines(vector) => vector.y * WHEEL_LINE_PX,
        WheelDelta::Pages(vector) => vector.y * WHEEL_PAGE_PX,
    };
    narrow_to_f32(pixels)
}

/// `f64` → `f32`; fora da faixa vira infinito, que os construtores recusam.
fn narrow_to_f32(value: f64) -> f32 {
    // A std não tem `From<f64>` para f32: o `as` arredonda e satura em
    // infinito, e quem recebe confere a finitude.
    #[expect(
        clippy::as_conversions,
        clippy::cast_possible_truncation,
        reason = "o resultado passa pela checagem de finitude de quem o recebe"
    )]
    let narrowed = value as f32;
    narrowed
}

/// O traçado pontilhado: ponto do tamanho da linha, vão de duas linhas. O
/// viewport e a miniatura da biblioteca desenham o grid com a mesma conta.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::viewport::grid_dash_array;
/// use daidalos_core::document::GridLineStyle;
///
/// assert_eq!(grid_dash_array(GridLineStyle::Dotted, 1.5), Some("1.5 3".to_owned()));
/// assert_eq!(grid_dash_array(GridLineStyle::Line, 1.5), None);
/// ```
#[must_use]
pub fn grid_dash_array(style: GridLineStyle, stroke_width: f32) -> Option<String> {
    match style {
        GridLineStyle::Line => None,
        GridLineStyle::Dotted => Some(format!("{stroke_width} {}", stroke_width * 2.0)),
    }
}

/// O mapa no viewport: fundo (o do documento; sem ele, o pergaminho), cena de
/// carga (só com `scene`), as camadas visíveis de `document` (um
/// `g.map-layer` por camada, de Chão, de Paredes ou de Objetos, com a opacidade dela), com a iluminação ligada
/// o mapa de luz (`g.lighting`) multiplicando o que está embaixo, grid das células visíveis
/// por cima, cruz de origem, o contorno de cada área, o marcador de cada luz e o pino de cada nota das camadas visíveis, com `selection` a caixa da seleção e as alças e,
/// com `draft`, a prévia do traço por cima de tudo; `pending` é a pintura em
/// andamento, desenhada na camada dela como se já estivesse no documento. A
/// área de exportação do documento tem a borda tracejada; com `marking` (o modo
/// de marcar) vale o retângulo em marcação, com as alças. Erro da câmera (coordenada fora do mundo) desenha só o fundo.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::camera::{Camera, ViewportSize};
/// use daidalos_app::editor::viewport::Viewport;
/// use daidalos_core::document::GridSettings;
/// use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
/// use dioxus::prelude::*;
///
/// fn map() -> Element {
///     let camera = Camera::new(WorldPoint::new(0.0, 0.0).expect("finite"), PixelsPerCell::DEFAULT);
///     let size = ViewportSize::new(956.0, 718.0).expect("valid size");
///     rsx! { Viewport { camera, size, grid: GridSettings::default() } }
/// }
/// # let mut dom = VirtualDom::new(map);
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("<svg"));
/// ```
#[component]
pub fn Viewport(
    camera: Camera,
    size: ViewportSize,
    grid: GridSettings,
    #[props(default = MAP_BACKGROUND_DEFAULT)] background: Color,
    #[props(default)] scene: Option<Rc<StressScene>>,
    #[props(default)] document: Option<Rc<MapDocument>>,
    #[props(default)] selection: Option<SelectionView>,
    #[props(default)] draft: Option<DraftView>,
    #[props(default)] pending: Option<PendingPaint>,
    #[props(default)] marking: Option<ExportAreaDraft>,
) -> Element {
    let export_area = marking.map_or_else(
        || document.as_deref().and_then(MapDocument::export_area),
        |draft| draft.area(),
    );
    let lines = grid_path(camera, size, grid).unwrap_or_else(|error| {
        tracing::warn!(%error, "grid outside the representable world");
        String::new()
    });
    let cross = origin_cross_path(camera).unwrap_or_default();
    let stroke_width = grid_stroke_width(camera, grid);
    // A cena de carga não é um documento aberto, mas a luz dela sai de um.
    let lit = document
        .clone()
        .or_else(|| scene.as_deref().map(StressScene::lit_document));
    rsx! {
        svg {
            class: "viewport-canvas",
            width: "100%",
            height: "100%",
            "aria-hidden": "true",
            rect { width: "100%", height: "100%", fill: background.to_hex() }
            if let Some(scene) = scene {
                MapLayers { camera, size, document: scene.painted_document(), pending: None }
                StressLayer { camera, size, scene }
            }
            if let Some(document) = document {
                MapLayers { camera, size, document, pending }
            }
            if let Some(document) = lit.clone() {
                LightingLayer { camera, size, document }
            }
            path {
                class: "viewport-grid",
                d: lines,
                fill: "none",
                stroke: grid.color.to_hex(),
                stroke_opacity: "{grid.opacity.get()}",
                stroke_width: "{stroke_width}",
                stroke_dasharray: grid_dash_array(grid.style, stroke_width),
            }
            path { class: "origin-cross", d: cross }
            if let Some(document) = lit.clone() {
                AreaOutlines { camera, document: document.clone() }
                LightMarkers { camera, document }
            }
            if let Some(area) = export_area {
                ExportAreaOutline { camera, area, handles: marking.is_some() }
            }
            if let Some(document) = lit {
                NotePins { camera, size, document }
            }
            if let Some(selection) = selection {
                SelectionOverlay { camera, selection }
            }
            if let Some(draft) = draft {
                DraftOverlay { camera, draft }
            }
        }
    }
}

#[cfg(test)]
mod tests;
