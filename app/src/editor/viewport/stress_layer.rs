//! A cena de carga no viewport: os objetos que tocam a vista, desenhados pelo
//! mesmo caminho das camadas de Objetos (`object_layer`), e as paredes que
//! tocam as células visíveis num `path` só. Toda posição de tela sai da
//! [`Camera`].

use std::fmt::Write as _;
use std::rc::Rc;

use daidalos_core::document::{LayerId, PlacedObject};
use daidalos_core::geometry::WorldPoint;
use dioxus::prelude::*;

use super::narrow_to_f32;
use super::object_layer::{
    ObjectDataCache, ObjectDefs, ObjectGroup, ObjectImage, ObjectImageDef, ObjectLayerSvg,
    TintFilter, TintFilterDef, object_svg,
};
use super::shape_layer::visible_world;
use crate::editor::camera::{Camera, CameraError, CellRange, ViewportSize};
use crate::editor::stress_scene::{STRESS_WALL_COLOR, StressScene, StressWall};

/// A parede tem 0,25 célula de espessura.
const WALL_THICKNESS_CELLS: f32 = 0.25;

/// Os objetos da cena cuja caixa toca as células visíveis, na ordem de
/// desenho (o mesmo culling das camadas de Objetos).
///
/// # Errors
///
/// [`CameraError::World`] quando a vista sai do mundo representável.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::camera::{Camera, ViewportSize};
/// use daidalos_app::editor::stress_scene::StressScene;
/// use daidalos_app::editor::viewport::visible_objects;
/// use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
///
/// let camera = Camera::new(WorldPoint::new(-1000.0, 0.0)?, PixelsPerCell::DEFAULT);
/// let size = ViewportSize::new(956.0, 718.0)?;
/// assert!(visible_objects(camera, size, &StressScene::generate(7))?.is_empty());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn visible_objects(
    camera: Camera,
    size: ViewportSize,
    scene: &StressScene,
) -> Result<Vec<&PlacedObject>, CameraError> {
    let view = visible_world(camera, size)?;
    Ok(scene
        .objects()
        .iter()
        .filter(|object| object.bounds().intersects(view))
        .collect())
}

/// A camada da cena e o que o `<defs>` precisa para ela.
type DrawnObjects = (ObjectLayerSvg, Vec<ObjectImage>, Vec<TintFilter>);

/// Os objetos visíveis na tela, com as imagens e os filtros deles.
fn drawn_objects(
    camera: Camera,
    size: ViewportSize,
    scene: &StressScene,
    cache: &ObjectDataCache,
) -> Result<DrawnObjects, CameraError> {
    let mut defs = ObjectDefs::new(None, cache);
    let objects = visible_objects(camera, size, scene)?
        .into_iter()
        .map(|object| object_svg(camera, object, &mut defs))
        .collect::<Result<Vec<_>, _>>()?;
    let layer = ObjectLayerSvg {
        id: LayerId::THIRD,
        opacity: 1.0,
        objects,
    };
    let (images, filters) = defs.into_parts();
    Ok((layer, images, filters))
}

/// O caminho de todas as paredes que tocam as células visíveis: um `M…L…`
/// por parede, pelos cantos de célula.
///
/// # Errors
///
/// [`CameraError::World`] quando a vista sai do mundo representável.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::camera::{Camera, ViewportSize};
/// use daidalos_app::editor::stress_scene::StressScene;
/// use daidalos_app::editor::viewport::wall_path;
/// use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
///
/// let camera = Camera::new(WorldPoint::new(0.0, 0.0)?, PixelsPerCell::new(10.0)?);
/// let size = ViewportSize::new(2000.0, 2000.0)?;
/// let path = wall_path(camera, size, &StressScene::generate(7))?;
/// assert_eq!(path.matches('M').count(), 300);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn wall_path(
    camera: Camera,
    size: ViewportSize,
    scene: &StressScene,
) -> Result<String, CameraError> {
    let cells = camera.visible_cells(size)?;
    let mut path = String::new();
    for wall in scene
        .walls()
        .iter()
        .filter(|wall| wall_touches(wall, cells))
    {
        push_wall(&mut path, camera, wall)?;
    }
    Ok(path)
}

fn push_wall(path: &mut String, camera: Camera, wall: &StressWall) -> Result<(), CameraError> {
    for (position, corner) in wall.corners.iter().enumerate() {
        let world = WorldPoint::new(cell_edge(corner.x()), cell_edge(corner.y()))?;
        let at = camera.world_to_screen(world)?;
        let command = if position == 0 { 'M' } else { 'L' };
        // Escrever numa String não falha.
        let _ = write!(path, "{command}{:.1} {:.1}", at.x(), at.y());
    }
    Ok(())
}

/// A caixa da parede (cantos de célula) cruza as células visíveis: a célula
/// `last` vai até o canto `last + 1`.
fn wall_touches(wall: &StressWall, cells: CellRange) -> bool {
    let xs = wall.corners.iter().map(|corner| corner.x());
    let ys = wall.corners.iter().map(|corner| corner.y());
    let (first, last) = (cells.first(), cells.last());
    spans_meet(xs, first.x(), last.x().saturating_add(1))
        && spans_meet(ys, first.y(), last.y().saturating_add(1))
}

fn spans_meet(values: impl Iterator<Item = i32> + Clone, low: i32, high: i32) -> bool {
    let (Some(min), Some(max)) = (values.clone().min(), values.max()) else {
        return false;
    };
    max >= low && min <= high
}

/// Espessura da parede na tela: 0,25 célula vezes o zoom (2,5 px no zoom
/// mínimo de 10 px por célula).
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::camera::Camera;
/// use daidalos_app::editor::viewport::wall_stroke_width;
/// use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
///
/// let camera = Camera::new(WorldPoint::new(0.0, 0.0)?, PixelsPerCell::DEFAULT);
/// assert!((wall_stroke_width(camera) - 17.5).abs() < 1e-5);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn wall_stroke_width(camera: Camera) -> f32 {
    WALL_THICKNESS_CELLS * camera.zoom().get()
}

/// A borda de célula `index` como coordenada do mundo. `i32` → `f64` é
/// exato; o estreitamento para `f32` só arredonda acima de 2²⁴ células.
fn cell_edge(index: i32) -> f32 {
    narrow_to_f32(f64::from(index))
}

/// A cena de carga na tela: um `<use>` por objeto visível e um `path` com as
/// paredes visíveis. Erro da câmera desenha a camada vazia.
#[component]
pub(super) fn StressLayer(camera: Camera, size: ViewportSize, scene: Rc<StressScene>) -> Element {
    let cache = use_hook(ObjectDataCache::default);
    let drawn = drawn_objects(camera, size, &scene, &cache)
        .inspect_err(
            |error| tracing::warn!(%error, "stress objects outside the representable world"),
        )
        .ok();
    let walls = wall_path(camera, size, &scene).unwrap_or_default();
    rsx! {
        g { class: "stress-scene",
            if let Some((layer, images, filters)) = drawn {
                defs {
                    for image in images {
                        ObjectImageDef { key: "{image.id}", image }
                    }
                    for filter in filters {
                        TintFilterDef { key: "{filter.id}", filter }
                    }
                }
                ObjectGroup { layer }
            }
            path {
                class: "stress-walls",
                d: walls,
                fill: "none",
                stroke: STRESS_WALL_COLOR.to_hex(),
                stroke_width: "{wall_stroke_width(camera)}",
                stroke_linejoin: "round",
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::viewport::{Viewport, ViewportProps};
    use daidalos_core::document::GridSettings;
    use daidalos_core::geometry::CellCoord;
    use daidalos_core::geometry::{PixelsPerCell, WorldRect};

    fn camera_at(x: f32, y: f32, zoom: f32) -> Camera {
        let origin = WorldPoint::new(x, y).expect("test origin is finite");
        Camera::new(
            origin,
            PixelsPerCell::new(zoom).expect("test zoom is in range"),
        )
    }

    fn screen_956_by_718() -> ViewportSize {
        ViewportSize::new(956.0, 718.0).expect("test size is valid")
    }

    fn wall(corners: &[(i32, i32)]) -> StressWall {
        StressWall {
            corners: corners.iter().map(|&(x, y)| CellCoord::new(x, y)).collect(),
        }
    }

    fn range(first: (i32, i32), last: (i32, i32)) -> CellRange {
        let camera = camera_at(
            cell_edge(first.0),
            cell_edge(first.1),
            PixelsPerCell::DEFAULT.get(),
        );
        let width = cell_edge(last.0 - first.0 + 1) * 70.0 - 1.0;
        let height = cell_edge(last.1 - first.1 + 1) * 70.0 - 1.0;
        let size = ViewportSize::new(width, height).expect("positive size");
        camera.visible_cells(size).expect("inside the world")
    }

    #[test]
    fn draws_only_the_objects_touching_the_visible_cells() {
        let scene = StressScene::generate(7);
        let objects = visible_objects(camera_at(0.0, 0.0, 70.0), screen_956_by_718(), &scene)
            .expect("inside the world");
        // 956×718 a 70 px: o mundo visível é 0..14 × 0..11.
        let view = WorldRect::from_corners(
            WorldPoint::new(0.0, 0.0).expect("finite"),
            WorldPoint::new(14.0, 11.0).expect("finite"),
        );
        let expected: Vec<_> = scene
            .objects()
            .iter()
            .filter(|object| object.bounds().intersects(view))
            .collect();
        assert_eq!(objects, expected);
        assert!(!objects.is_empty() && objects.len() < 3_000);
    }

    #[test]
    fn whole_map_at_minimum_zoom_on_a_big_screen_draws_every_object() {
        let scene = StressScene::generate(7);
        let size = ViewportSize::new(2100.0, 2100.0).expect("valid size");
        let objects =
            visible_objects(camera_at(-2.0, -2.0, 10.0), size, &scene).expect("inside the world");
        assert_eq!(objects.len(), 3_000);
    }

    #[test]
    fn camera_far_from_the_map_draws_nothing() {
        let scene = StressScene::generate(7);
        let camera = camera_at(-1_000.0, -1_000.0, 70.0);
        let objects = visible_objects(camera, screen_956_by_718(), &scene).expect("in the world");
        let walls = wall_path(camera, screen_956_by_718(), &scene).expect("in the world");
        assert!(objects.is_empty(), "{objects:?}");
        assert_eq!(walls, "");
    }

    #[test]
    fn wall_touching_the_far_corner_of_the_last_cell_is_drawn() {
        // Células 0..=13 vão até o canto 14.
        assert!(wall_touches(
            &wall(&[(14, 3), (18, 3)]),
            range((0, 0), (13, 10))
        ));
        assert!(!wall_touches(
            &wall(&[(15, 3), (18, 3)]),
            range((0, 0), (13, 10))
        ));
    }

    #[test]
    fn wall_crossing_the_view_without_a_corner_inside_is_drawn() {
        assert!(wall_touches(
            &wall(&[(-5, 4), (30, 4)]),
            range((0, 0), (13, 10))
        ));
        assert!(!wall_touches(
            &wall(&[(-5, 40), (30, 40)]),
            range((0, 0), (13, 10))
        ));
    }

    #[test]
    fn wall_path_goes_corner_by_corner_in_screen_pixels() {
        let mut path = String::new();
        push_wall(
            &mut path,
            camera_at(-1.0, 0.0, 70.0),
            &wall(&[(0, 0), (0, 2), (3, 2)]),
        )
        .expect("inside the world");
        assert_eq!(path, "M70.0 0.0L70.0 140.0L280.0 140.0");
    }

    #[test]
    fn wall_is_a_quarter_cell_thick() {
        assert!((wall_stroke_width(camera_at(0.0, 0.0, 10.0)) - 2.5).abs() < 1e-5);
        assert!((wall_stroke_width(camera_at(0.0, 0.0, 400.0)) - 100.0).abs() < 1e-3);
    }

    #[test]
    fn viewport_draws_the_scene_under_the_grid() {
        let props = ViewportProps::builder()
            .camera(camera_at(0.0, 0.0, 70.0))
            .size(screen_956_by_718())
            .grid(GridSettings::default())
            .scene(Some(Rc::new(StressScene::generate(7))))
            .build();
        let mut dom = VirtualDom::new_with_props(Viewport, props);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let scene_at = html.find("class=\"stress-scene\"").expect("scene layer");
        let grid_at = html.find("class=\"viewport-grid\"").expect("grid");
        assert!(scene_at < grid_at, "{html}");
        assert!(html.contains("class=\"stress-walls\""), "{html}");
    }
    #[test]
    fn viewport_draws_each_object_as_a_use_of_its_image_defined_once() {
        let scene = Rc::new(StressScene::generate(7));
        let camera = camera_at(0.0, 0.0, 17.5);
        let seen = visible_objects(camera, screen_956_by_718(), &scene)
            .expect("inside the world")
            .len();
        let props = ViewportProps::builder()
            .camera(camera)
            .size(screen_956_by_718())
            .grid(GridSettings::default())
            .scene(Some(Rc::clone(&scene)))
            .build();
        let mut dom = VirtualDom::new_with_props(Viewport, props);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert_eq!(html.matches("<use ").count(), seen);
        assert_eq!(html.matches("id=\"obj-b-barril\"").count(), 1);
        assert!(html.contains("href=\"data:image/png;base64,"));
        assert!(!html.contains("data-object-missing"));
    }

    #[test]
    fn viewport_filters_the_tinted_objects_of_the_scene() {
        let props = ViewportProps::builder()
            .camera(camera_at(0.0, 0.0, 17.5))
            .size(screen_956_by_718())
            .grid(GridSettings::default())
            .scene(Some(Rc::new(StressScene::generate(7))))
            .build();
        let mut dom = VirtualDom::new_with_props(Viewport, props);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("<filter id=\"tint-"), "{html}");
        assert!(html.contains("filter=\"url(#tint-"), "{html}");
    }
}
