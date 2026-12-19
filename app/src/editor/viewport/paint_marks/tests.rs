use std::rc::Rc;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    AreaFill, BrushPath, BrushWidth, CellSet, Color, ContentHash, DocumentName, FloorGeometry,
    GridSettings, LayerId, MapDocument, Paint, Rotation, ShapeId, Softness, TextureOffset,
    TextureRef, TextureScale,
};
use daidalos_core::geometry::{CellCoord, PixelsPerCell, ShapeGeometry, WorldPoint, WorldRect};
use dioxus::prelude::*;
use uuid::Uuid;

use super::super::{PendingPaint, Viewport, ViewportProps};
use crate::editor::camera::{Camera, ViewportSize};

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).unwrap()
}

fn path(points: &[(f32, f32)], width: f32, softness: f32) -> BrushPath {
    let points = points.iter().map(|&(x, y)| point(x, y)).collect();
    let width = BrushWidth::new(width).unwrap();
    BrushPath::new(points, width, Softness::new(softness).unwrap()).unwrap()
}

fn item(id: u128, geometry: impl Into<FloorGeometry>, color: u8) -> AreaFill {
    let id = ShapeId::from_uuid(Uuid::from_u128(id));
    let paint = Paint::Solid(Color::rgb(0, 0, color));
    AreaFill::new(id, geometry, Some(paint), None)
}

fn brush(id: u128, points: &[(f32, f32)], width: f32, softness: f32) -> AreaFill {
    let stroke = FloorGeometry::Brush(path(points, width, softness));
    item(id, stroke, 1)
}

fn room(id: u128, color: u8) -> AreaFill {
    let rect = WorldRect::from_corners(point(1.0, 1.0), point(9.0, 7.0));
    item(id, ShapeGeometry::rect(rect).unwrap(), color)
}

fn cells(id: u128, at: &[(i32, i32)], color: u8) -> AreaFill {
    let at = at.iter().map(|&(x, y)| CellCoord::new(x, y)).collect();
    let patch = FloorGeometry::Cells(CellSet::new(at).unwrap());
    item(id, patch, color)
}

fn crypt(items: Vec<AreaFill>) -> MapDocument {
    let mut map = MapDocument::new(DocumentName::new("Cripta").unwrap());
    for shape in items {
        let layer = LayerId::FIRST;
        EditCommand::AddShape { layer, shape }
            .apply(&mut map)
            .unwrap();
    }
    map
}

/// 70 px por célula com a origem do mundo em (−1, −1) da tela.
fn render_pending(items: Vec<AreaFill>, pending: Option<PendingPaint>) -> String {
    let camera = Camera::new(point(-1.0, -1.0), PixelsPerCell::DEFAULT);
    let props = ViewportProps::builder()
        .camera(camera)
        .size(ViewportSize::new(956.0, 718.0).unwrap())
        .grid(GridSettings::default())
        .document(Some(Rc::new(crypt(items))))
        .pending(pending)
        .build();
    let mut dom = VirtualDom::new_with_props(Viewport, props);
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

fn render(items: Vec<AreaFill>) -> String {
    render_pending(items, None)
}

#[test]
fn hard_stroke_is_a_round_line_of_its_width_without_mask() {
    let html = render(vec![brush(1, &[(1.0, 1.0), (5.0, 1.0)], 1.0, 0.0)]);
    let line = "<path d=\"M140.0 140.0L420.0 140.0\" fill=\"none\" stroke=\"#000001\" \
                stroke-width=\"70\" stroke-linecap=\"round\" stroke-linejoin=\"round\"";
    assert!(html.contains(line), "{html}");
    assert!(!html.contains("<mask"), "{html}");
}

#[test]
fn soft_stroke_blurs_the_mask_by_the_deviation_in_pixels() {
    let html = render(vec![brush(1, &[(1.0, 1.0), (5.0, 1.0)], 2.0, 1.0)]);
    assert!(html.contains("stdDeviation=\"17.5\""), "{html}");
    let filter = "filterUnits=\"userSpaceOnUse\" x=\"-35\" y=\"-35\" width=\"630\" height=\"350\"";
    assert!(html.contains(filter), "{html}");
    let mask = "maskUnits=\"userSpaceOnUse\" x=\"17.5\" y=\"17.5\" width=\"525\" height=\"245\"";
    assert!(html.contains(mask), "{html}");
    let silhouette = "<path d=\"M140.0 140.0L420.0 140.0\" fill=\"none\" stroke=\"#fff\" \
                      stroke-width=\"70\"";
    assert!(html.contains(silhouette), "{html}");
}

#[test]
fn soft_stroke_paint_fills_the_box_through_the_mask_without_blur() {
    let html = render(vec![brush(1, &[(1.0, 1.0), (5.0, 1.0)], 2.0, 1.0)]);
    let paint = "<rect x=\"17.5\" y=\"17.5\" width=\"525\" height=\"245\" fill=\"#000001\" \
                 mask=\"url(#mask-00000000-0000-0000-0000-000000000001)\"";
    assert!(html.contains(paint), "{html}");
}

#[test]
fn single_point_stroke_is_a_dot() {
    let html = render(vec![brush(1, &[(3.0, 3.0)], 2.0, 0.0)]);
    assert!(html.contains("d=\"M280.0 280.0L280.0 280.0\""), "{html}");
}

#[test]
fn erased_shape_is_masked_with_the_cut_in_black() {
    let cut = path(&[(2.0, 2.0), (4.0, 2.0)], 1.0, 0.0);
    let html = render(vec![room(1, 2).erased(cut)]);
    let hole = "<path d=\"M210.0 210.0L350.0 210.0\" fill=\"none\" stroke=\"#000\" \
                stroke-width=\"70\"";
    assert!(html.contains(hole), "{html}");
    assert!(html.contains("fill=\"#fff\""), "{html}");
    assert!(
        html.contains("<g mask=\"url(#mask-00000000-0000-0000-0000-000000000001)\"><rect x=\"140\" y=\"140\" width=\"560\" height=\"420\""),
        "{html}"
    );
    assert!(!html.contains("feGaussianBlur"), "{html}");
}

#[test]
fn soft_cut_has_its_own_blur() {
    let cut = path(&[(2.0, 2.0)], 2.0, 1.0);
    let html = render(vec![room(1, 2).erased(cut)]);
    assert!(html.contains("stdDeviation=\"17.5\""), "{html}");
    assert!(
        html.contains("stroke=\"#000\" stroke-width=\"70\""),
        "{html}"
    );
}

#[test]
fn neighbouring_cells_of_an_item_are_one_path() {
    let html = render(vec![cells(1, &[(0, 0), (1, 0)], 3)]);
    let patch = "<path d=\"M70.0 70.0H140.0V140.0H70.0ZM140.0 70.0H210.0V140.0H140.0Z\" \
                 fill=\"#000003\"";
    assert!(html.contains(patch), "{html}");
    assert_eq!(html.matches("#000003").count(), 1, "{html}");
}

#[test]
fn shape_stroke_and_cells_keep_the_layer_order() {
    let stroke = brush(2, &[(2.0, 2.0)], 1.0, 0.0);
    let html = render(vec![room(1, 9), stroke, cells(3, &[(3, 3)], 3)]);
    let order: Vec<usize> = ["#000009", "#000001", "#000003"]
        .iter()
        .map(|color| html.find(color).expect(color))
        .collect();
    assert!(order.is_sorted(), "{order:?}");
}

#[test]
fn items_outside_the_view_add_no_defs() {
    let far = brush(1, &[(100.0, 100.0)], 2.0, 1.0);
    let html = render(vec![far]);
    assert!(!html.contains("<defs"), "{html}");
}

#[test]
fn mask_of_a_stroke_leaving_the_view_stops_at_the_visible_cells() {
    let long = brush(1, &[(11.0, 1.0), (40.0, 1.0)], 2.0, 1.0);
    let html = render(vec![long]);
    // Vista até a célula 12 (x = 13 do mundo → 980 px); caixa desde 9,25.
    let mask = "x=\"717.5\" y=\"17.5\" width=\"262.5\" height=\"245\"";
    assert!(html.contains(mask), "{html}");
}

#[test]
fn missing_texture_of_a_stroke_uses_the_fallback_color() {
    let paint = Paint::Texture {
        texture: TextureRef::Upload {
            hash: ContentHash::from_hex(&"ab".repeat(32)).unwrap(),
        },
        scale: TextureScale::DEFAULT,
        fallback: Color::rgb(9, 8, 7),
        rotation: Rotation::default(),
        offset: TextureOffset::default(),
    };
    let stroke = FloorGeometry::Brush(path(&[(2.0, 2.0)], 1.0, 0.0));
    let id = ShapeId::from_uuid(Uuid::from_u128(1));
    let html = render(vec![AreaFill::new(id, stroke, Some(paint), None)]);
    assert!(html.contains("stroke=\"#090807\""), "{html}");
    assert!(html.contains("data-texture-missing=\"true\""), "{html}");
}

fn pending(shapes: Vec<AreaFill>, removed: &[u128]) -> PendingPaint {
    let removed = removed
        .iter()
        .map(|&id| ShapeId::from_uuid(Uuid::from_u128(id)))
        .collect();
    PendingPaint {
        layer: LayerId::FIRST,
        shapes,
        removed,
    }
}

#[test]
fn pending_paint_is_drawn_without_touching_the_document() {
    let items = vec![room(1, 9), room(2, 8)];
    let new = cells(3, &[(3, 3)], 3);
    let html = render_pending(items, Some(pending(vec![room(1, 7), new], &[2])));
    let replaced = html.find("#000007").expect("replaced item");
    let added = html.find("#000003").expect("new item");
    assert!(replaced < added, "{html}");
    assert!(!html.contains("#000009"), "{html}");
    assert!(!html.contains("#000008"), "{html}");
}
