//! Schema 8: item de chão com traço, células e recortes.

use super::*;
use crate::document::{BrushPath, BrushWidth, CellSet, FloorGeometry, Softness};
use crate::geometry::CellCoord;

const SCHEMA_7_SHAPE: &str = r##"{"id":"00000000-0000-0000-0000-000000000001","geometry":{"kind":"rect","min":[1.0,1.0],"max":[9.0,7.0]},"fill":{"kind":"color","color":"#8a8273"},"stroke":null}"##;

fn path(from: (f32, f32), to: (f32, f32), width: f32) -> BrushPath {
    let points = vec![point(from.0, from.1), point(to.0, to.1)];
    let width = BrushWidth::new(width).unwrap();
    BrushPath::new(points, width, Softness::new(0.5).unwrap()).unwrap()
}

fn painted(id: u128, geometry: FloorGeometry) -> AreaFill {
    let id = ShapeId::from_uuid(Uuid::from_u128(id));
    let paint = Paint::Solid(Color::rgb(1, 2, 3));
    AreaFill::new(id, geometry, Some(paint), None)
}

fn painted_floor() -> MapDocument {
    let stroke = painted(3, FloorGeometry::Brush(path((0.0, 0.0), (4.0, 0.0), 2.0)));
    let cells = CellSet::new(vec![CellCoord::new(10, 10)]).unwrap();
    let patch = painted(4, FloorGeometry::Cells(cells));
    let erased = room().erased(path((2.0, 2.0), (3.0, 3.0), 1.0));
    crypt_with(vec![layer_with(1, vec![erased, stroke, patch])])
}

#[test]
fn schema_7_document_opens_as_schema_11_with_the_same_shape_and_no_erasures() {
    let json = REFERENCE_JSON
        .replace(r#""schema_version":11"#, r#""schema_version":7"#)
        .replace(r#""shapes":[]"#, &format!(r#""shapes":[{SCHEMA_7_SHAPE}]"#));
    let migrated = read(&json).unwrap();
    assert_eq!(migrated.schema_version().get(), 11);
    let item = &migrated.layers()[0].shapes()[0];
    assert_eq!(item.geometry(), room().geometry());
    assert_eq!(item.erasures(), []);
    let written = serde_json::to_string(&migrated).unwrap();
    assert!(written.contains(SCHEMA_7_SHAPE), "{written}");
}

#[test]
fn document_with_a_stroke_cells_and_an_erasure_round_trips() {
    let map = painted_floor();
    let json = serde_json::to_string(&map).unwrap();
    assert_eq!(read(&json).unwrap(), map);
    assert_eq!(
        json.matches(r#""erasures":[{"points":"#).count(),
        1,
        "{json}"
    );
}

#[test]
fn content_bounds_include_half_the_width_of_a_stroke() {
    let stroke = painted(3, FloorGeometry::Brush(path((0.0, 0.0), (4.0, 0.0), 2.0)));
    let map = crypt_with(vec![layer_with(1, vec![stroke])]);
    let expected = WorldRect::from_corners(point(-1.0, -1.0), point(5.0, 1.0));
    assert_eq!(map.content_bounds(), Some(expected));
}
