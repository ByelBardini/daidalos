use super::*;
use crate::document::{AreaFill, Color, DocumentName, ObjectRef, Paint, ShapeId, TextureRef};
use crate::export::{RegionError, export_region};
use crate::geometry::{CellCoord, ShapeGeometry, WorldPoint, WorldRect};

const RED: Color = Color::rgb(255, 0, 0);
const BLUE: Color = Color::rgb(0, 0, 255);

struct NoImages;

impl RenderAssets for NoImages {
    fn texture(&self, _: &TextureRef) -> Option<&[u8]> {
        None
    }

    fn object(&self, _: &ObjectRef) -> Option<&[u8]> {
        None
    }
}

fn blank() -> MapDocument {
    MapDocument::new(DocumentName::new("Cripta").unwrap())
}

fn paint_room(map: &mut MapDocument, x: (f32, f32), rows: f32, color: Color) {
    let corner = |x, y| WorldPoint::new(x, y).unwrap();
    let rect = WorldRect::from_corners(corner(x.0, 0.0), corner(x.1, rows));
    let id = ShapeId::from_uuid(uuid::Uuid::from_u128(u128::from(x.0.to_bits())));
    let geometry = ShapeGeometry::rect(rect).unwrap();
    let shape = AreaFill::new(id, geometry, Some(Paint::Solid(color)), None);
    let layer = map.layer_mut(LayerId::FIRST).unwrap();
    layer.shapes_mut().push(shape);
}

/// Vermelho até a coluna `split` e azul dali em diante, com a área marcada.
fn halves(columns: u16, rows: u16, split: f32) -> MapDocument {
    let mut map = marked(columns, rows);
    let (columns, rows) = (f32::from(columns), f32::from(rows));
    paint_room(&mut map, (0.0, split), rows, RED);
    paint_room(&mut map, (split, columns), rows, BLUE);
    map
}

fn marked(columns: u16, rows: u16) -> MapDocument {
    let mut map = blank();
    let area = ExportArea::new(CellCoord::new(0, 0), columns.into(), rows.into()).unwrap();
    map.set_export_area(Some(area));
    map
}

fn request(area: AreaChoice, max_side: u16) -> PreviewRequest {
    PreviewRequest {
        layers: vec![LayerId::FIRST],
        grid: false,
        lighting: false,
        area,
        max_side,
    }
}

fn preview(map: &MapDocument, max_side: u16) -> Preview {
    render_preview(map, &request(AreaChoice::Marked, max_side), &NoImages).unwrap()
}

/// O tamanho do PNG devolvido, que tem de ser o declarado.
fn size_of(preview: &Preview) -> (u32, u32) {
    let picture = image::load_from_memory(&preview.png).unwrap();
    assert_eq!(
        (picture.width(), picture.height()),
        (preview.width, preview.height)
    );
    (preview.width, preview.height)
}

fn pixel(preview: &Preview, x: u32, y: u32) -> [u8; 3] {
    let picture = image::load_from_memory(&preview.png).unwrap();
    picture.into_rgb8().get_pixel(x, y).0
}

#[test]
fn map_of_30_by_20_cells_gets_longest_side_400_and_keeps_the_proportion() {
    assert_eq!(size_of(&preview(&marked(30, 20), 400)), (400, 267));
}

#[test]
fn map_of_500_by_500_cells_is_reduced_to_400_by_400() {
    assert_eq!(size_of(&preview(&marked(500, 500), 400)), (400, 400));
}

#[test]
fn small_area_scales_up_without_passing_max_side() {
    assert_eq!(size_of(&preview(&marked(2, 1), 400)), (400, 200));
}

#[test]
fn small_area_stops_at_400_pixels_per_cell() {
    assert_eq!(size_of(&preview(&marked(2, 1), 1000)), (800, 400));
}

#[test]
fn side_that_would_round_to_zero_keeps_one_pixel() {
    assert_eq!(size_of(&preview(&marked(1000, 1), 400)), (400, 1));
}

#[test]
fn max_side_zero_counts_as_one() {
    assert_eq!(size_of(&preview(&marked(30, 20), 0)), (1, 1));
}

#[test]
fn content_choice_covers_the_drawing_with_the_export_border() {
    let mut map = blank();
    paint_room(&mut map, (0.0, 10.0), 6.0, RED);
    let asked = request(AreaChoice::Content, 120);
    let preview = render_preview(&map, &asked, &NoImages).unwrap();
    let expected = ExportArea::new(CellCoord::new(-1, -1), 12, 8).unwrap();
    assert_eq!(preview.area, expected);
    assert_eq!(size_of(&preview), (120, 80));
}

#[test]
fn marked_choice_covers_the_marked_area_and_not_the_drawing() {
    let mut map = marked(4, 5);
    paint_room(&mut map, (0.0, 10.0), 6.0, RED);
    let expected = ExportArea::new(CellCoord::new(0, 0), 4, 5).unwrap();
    assert_eq!(preview(&map, 50).area, expected);
}

#[test]
fn content_without_a_drawing_is_refused_as_empty() {
    let asked = request(AreaChoice::Content, 400);
    let refused = render_preview(&blank(), &asked, &NoImages);
    assert!(
        matches!(refused, Err(ExportError::Region(RegionError::Empty))),
        "{refused:?}"
    );
}

#[test]
fn marked_choice_without_a_marked_area_is_refused() {
    let asked = request(AreaChoice::Marked, 400);
    let refused = render_preview(&blank(), &asked, &NoImages);
    assert!(
        matches!(refused, Err(ExportError::Region(RegionError::NoMarkedArea))),
        "{refused:?}"
    );
}

#[test]
fn layer_left_out_of_the_list_does_not_show() {
    let mut asked = request(AreaChoice::Marked, 100);
    asked.layers = Vec::new();
    let hidden = render_preview(&halves(50, 50, 25.0), &asked, &NoImages).unwrap();
    let empty = render_preview(&marked(50, 50), &asked, &NoImages).unwrap();
    assert_eq!(hidden.png, empty.png);
    assert_ne!(pixel(&hidden, 10, 10), [255, 0, 0]);
}

#[test]
fn red_floor_stays_red_at_its_place_after_the_reduction() {
    // 1200 px de lado antes da redução: nove ladrilhos.
    let preview = preview(&halves(120, 120, 60.0), 400);
    for y in [0, 170, 171, 399] {
        assert_eq!(pixel(&preview, 0, y), [255, 0, 0], "linha {y}");
        assert_eq!(pixel(&preview, 199, y), [255, 0, 0], "linha {y}");
        assert_eq!(pixel(&preview, 200, y), [0, 0, 255], "linha {y}");
        assert_eq!(pixel(&preview, 399, y), [0, 0, 255], "linha {y}");
    }
}

#[test]
fn pixel_on_a_color_border_is_the_average_of_its_block() {
    // Bloco de 5 px: os pixels 250 e 251 são vermelhos; 252 a 254, azuis.
    let preview = preview(&halves(50, 50, 25.2), 100);
    let [red, green, blue] = pixel(&preview, 50, 50);
    assert!(red.abs_diff(102) <= 2, "vermelho {red}");
    assert_eq!(green, 0);
    assert!(blue.abs_diff(153) <= 2, "azul {blue}");
}

#[test]
fn same_input_gives_the_same_bytes() {
    let map = halves(30, 20, 7.5);
    assert_eq!(preview(&map, 400), preview(&map, 400));
}

#[test]
fn preview_area_is_the_one_the_export_would_use() {
    let map = halves(30, 20, 7.5);
    let options = request(AreaChoice::Content, 400).export_options();
    let exported = export_region(&map, &options).unwrap();
    let asked = request(AreaChoice::Content, 400);
    let preview = render_preview(&map, &asked, &NoImages).unwrap();
    assert_eq!(preview.area, exported);
}
