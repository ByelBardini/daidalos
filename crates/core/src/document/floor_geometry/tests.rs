use super::*;

const EPSILON: f32 = 1e-4;

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).unwrap()
}

fn rect(min: (f32, f32), max: (f32, f32)) -> WorldRect {
    WorldRect::from_corners(point(min.0, min.1), point(max.0, max.1))
}

fn cell_set(cells: &[(i32, i32)]) -> Result<CellSet, CellSetError> {
    CellSet::new(cells.iter().map(|&(x, y)| CellCoord::new(x, y)).collect())
}

fn cells(coords: &[(i32, i32)]) -> FloorGeometry {
    FloorGeometry::Cells(cell_set(coords).unwrap())
}

fn stroke(points: &[(f32, f32)]) -> FloorGeometry {
    let path = points.iter().map(|&(x, y)| point(x, y)).collect();
    FloorGeometry::Brush(BrushPath::new(path, BrushWidth::DEFAULT, Softness::DEFAULT).unwrap())
}

fn assert_distance(geometry: &FloorGeometry, from: (f32, f32), expected: f32) {
    let got = geometry.distance_to(point(from.0, from.1));
    assert!(
        (got - expected).abs() < EPSILON,
        "from {from:?}: expected {expected}, got {got}"
    );
    assert_eq!(
        geometry.contains(point(from.0, from.1)),
        expected == 0.0,
        "contains from {from:?}"
    );
}

#[test]
fn cell_set_without_cells_is_refused() {
    assert_eq!(cell_set(&[]), Err(CellSetError::Empty));
}

#[test]
fn cell_set_with_a_repeated_cell_is_refused_citing_it() {
    let refused = cell_set(&[(0, 0), (2, -3), (1, 0), (2, -3)]);
    assert_eq!(refused, Err(CellSetError::Duplicate { x: 2, y: -3 }));
}

#[test]
fn cell_set_keeps_the_cells_in_the_order_given() {
    let patch = cell_set(&[(3, 1), (0, 0)]).unwrap();
    assert_eq!(patch.cells(), [CellCoord::new(3, 1), CellCoord::new(0, 0)]);
}

#[test]
fn stroke_bounds_include_half_the_width() {
    let line = stroke(&[(0.0, 0.0), (4.0, 0.0)]);
    assert_eq!(line.bounds(), rect((-1.0, -1.0), (5.0, 1.0)));
}

#[test]
fn cell_bounds_cover_every_cell_to_its_far_corner() {
    assert_eq!(
        cells(&[(2, 1), (0, 0)]).bounds(),
        rect((0.0, 0.0), (3.0, 2.0))
    );
}

#[test]
fn shape_bounds_are_the_shape_own_bounds() {
    let room = ShapeGeometry::rect(rect((1.0, 1.0), (9.0, 7.0))).unwrap();
    assert_eq!(
        FloorGeometry::from(room).bounds(),
        rect((1.0, 1.0), (9.0, 7.0))
    );
}

#[test]
fn stroke_covers_half_the_width_around_its_path() {
    let line = stroke(&[(0.0, 0.0), (4.0, 0.0)]);
    assert_distance(&line, (2.0, 0.9), 0.0);
    assert_distance(&line, (2.0, 1.5), 0.5);
    assert_distance(&line, (7.0, 0.0), 2.0);
}

#[test]
fn single_point_stroke_is_a_disc() {
    let dab = stroke(&[(1.0, 1.0)]);
    assert_distance(&dab, (1.0, 1.9), 0.0);
    assert_distance(&dab, (4.0, 5.0), 4.0);
}

#[test]
fn cells_cover_their_squares_borders_included() {
    let patch = cells(&[(0, 0), (2, 0)]);
    assert_distance(&patch, (0.5, 0.5), 0.0);
    assert_distance(&patch, (1.0, 1.0), 0.0);
    assert_distance(&patch, (1.25, 0.5), 0.25);
    assert_distance(&patch, (6.0, 5.0), 5.0);
}

#[test]
fn negative_cells_cover_the_square_up_and_left_of_the_origin() {
    let patch = cells(&[(-1, -1)]);
    assert_distance(&patch, (-0.5, -0.5), 0.0);
    assert_distance(&patch, (0.5, -0.5), 0.5);
}

#[test]
fn rect_distance_is_to_the_nearest_side_or_corner() {
    let room: FloorGeometry = ShapeGeometry::rect(rect((0.0, 0.0), (2.0, 2.0)))
        .unwrap()
        .into();
    assert_distance(&room, (1.0, 1.0), 0.0);
    assert_distance(&room, (-1.5, 1.0), 1.5);
    assert_distance(&room, (5.0, 6.0), 5.0);
}

#[test]
fn ellipse_distance_is_along_the_normal() {
    let oval: FloorGeometry = ShapeGeometry::ellipse(point(0.0, 0.0), 3.0, 1.0)
        .unwrap()
        .into();
    assert_distance(&oval, (1.0, 0.5), 0.0);
    assert_distance(&oval, (5.0, 0.0), 2.0);
    assert_distance(&oval, (0.0, -4.0), 3.0);
    // Dois passos pela normal a partir do ponto de ângulo 45° (3·cos, sen).
    assert_distance(&oval, (2.753_776, 2.604_48), 2.0);
    assert_distance(&oval, (-2.753_776, -2.604_48), 2.0);
}

#[test]
fn concave_polygon_distance_is_to_the_edge_inside_the_notch() {
    let corners = [
        (0.0, 0.0),
        (4.0, 0.0),
        (4.0, 1.0),
        (1.0, 1.0),
        (1.0, 4.0),
        (0.0, 4.0),
    ];
    let hall: FloorGeometry =
        ShapeGeometry::polygon(corners.iter().map(|&(x, y)| point(x, y)).collect())
            .unwrap()
            .into();
    assert_distance(&hall, (0.5, 3.0), 0.0);
    assert_distance(&hall, (2.0, 2.0), 1.0);
    assert_distance(&hall, (-2.0, 2.0), 2.0);
}

#[test]
fn only_a_shape_item_exposes_its_shape() {
    assert_eq!(stroke(&[(0.0, 0.0)]).shape(), None);
    assert_eq!(cells(&[(0, 0)]).shape(), None);
}

fn assert_json_round_trip(json: &str, geometry: &FloorGeometry) {
    assert_eq!(serde_json::to_string(geometry).unwrap(), json);
    assert_eq!(
        &serde_json::from_str::<FloorGeometry>(json).unwrap(),
        geometry
    );
}

#[test]
fn brush_json_goes_and_comes_back_with_its_tag() {
    let softness = Softness::new(0.5).unwrap();
    let path = vec![point(0.0, 0.0), point(2.0, 1.0)];
    let drawn = BrushPath::new(path, BrushWidth::DEFAULT, softness).unwrap();
    assert_json_round_trip(
        r#"{"kind":"brush","points":[[0.0,0.0],[2.0,1.0]],"width":2.0,"softness":0.5}"#,
        &FloorGeometry::Brush(drawn),
    );
}

#[test]
fn cells_json_goes_and_comes_back_with_its_tag() {
    assert_json_round_trip(
        r#"{"kind":"cells","cells":[[0,0],[1,0]]}"#,
        &cells(&[(0, 0), (1, 0)]),
    );
}

#[test]
fn shape_json_is_the_same_as_before_floor_geometry() {
    let shapes = [
        ShapeGeometry::rect(rect((1.0, 1.0), (9.0, 7.0))).unwrap(),
        ShapeGeometry::ellipse(point(5.0, 4.0), 1.5, 1.0).unwrap(),
        ShapeGeometry::polygon(vec![point(9.0, 3.0), point(11.0, 3.0), point(11.0, 1.5)]).unwrap(),
    ];
    for shape in shapes {
        let json = serde_json::to_string(&shape).unwrap();
        let geometry = FloorGeometry::from(shape);
        assert_eq!(serde_json::to_string(&geometry).unwrap(), json);
        assert_eq!(
            serde_json::from_str::<FloorGeometry>(&json).unwrap(),
            geometry
        );
    }
}

#[test]
fn invalid_json_is_refused_with_the_constructor_message() {
    const CASES: [(&str, &str); 5] = [
        (
            r#"{"kind":"brush","points":[[0,0]],"width":20,"softness":0}"#,
            "got 20",
        ),
        (
            r#"{"kind":"brush","points":[],"width":2,"softness":0}"#,
            ">= 1 point",
        ),
        (r#"{"kind":"cells","cells":[]}"#, ">= 1 cell"),
        (r#"{"kind":"rect","min":[1,1],"max":[1,3]}"#, "got 0 × 2"),
        (r#"{"kind":"cells","cells":[[0,0]],"width":2}"#, "width"),
    ];
    for (json, cited) in CASES {
        let message = serde_json::from_str::<FloorGeometry>(json)
            .unwrap_err()
            .to_string();
        assert!(message.contains(cited), "{json}: {message}");
    }
}
