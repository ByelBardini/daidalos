use super::*;

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).unwrap()
}

fn points(pairs: &[(f32, f32)]) -> Vec<WorldPoint> {
    pairs.iter().map(|&(x, y)| point(x, y)).collect()
}

fn rect_box(a: (f32, f32), b: (f32, f32)) -> WorldRect {
    WorldRect::from_corners(point(a.0, a.1), point(b.0, b.1))
}

fn room() -> ShapeGeometry {
    ShapeGeometry::rect(rect_box((1.0, 1.0), (9.0, 7.0))).unwrap()
}

fn corridor() -> ShapeGeometry {
    ShapeGeometry::polygon(points(&[(9.0, 3.0), (11.0, 3.0), (11.0, 1.5)])).unwrap()
}

/// Vértices do pentágono regular de raio 10 na ordem 0, 2, 4, 1, 3: um laço.
fn pentagram() -> Vec<WorldPoint> {
    points(&[
        (0.0, -10.0),
        (5.88, 8.09),
        (-9.51, -3.09),
        (9.51, -3.09),
        (-5.88, 8.09),
    ])
}

#[test]
fn rect_without_width_is_refused_citing_the_size() {
    let refused = ShapeGeometry::rect(rect_box((1.0, 1.0), (1.0, 3.0))).unwrap_err();
    assert_eq!(
        refused,
        ShapeError::Rect {
            width: 0.0,
            height: 2.0
        }
    );
    assert_eq!(
        refused.to_string(),
        "rectangle must have width and height > 0 cells, got 0 × 2"
    );
}

#[test]
fn ellipse_with_zero_or_nan_radius_is_refused() {
    let refused = ShapeGeometry::ellipse(point(5.0, 4.0), 1.5, 0.0).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "ellipse radii must be > 0 cells, got (1.5, 0)"
    );
    for (rx, ry) in [(f32::NAN, 1.0), (1.0, -2.0), (f32::INFINITY, 1.0)] {
        let refused = ShapeGeometry::ellipse(point(0.0, 0.0), rx, ry);
        assert!(
            matches!(refused, Err(ShapeError::Ellipse { .. })),
            "{rx} {ry}"
        );
    }
}

#[test]
fn ellipse_whose_box_overflows_is_refused() {
    let refused = ShapeGeometry::ellipse(point(f32::MAX, 0.0), f32::MAX, 1.0);
    assert!(matches!(refused, Err(ShapeError::World(_))));
}

#[test]
fn polygon_with_two_distinct_points_is_refused() {
    let refused =
        ShapeGeometry::polygon(points(&[(0.0, 0.0), (1.0, 0.0), (0.0, 0.0)])).unwrap_err();
    assert_eq!(refused, ShapeError::TooFewPoints { count: 2 });
    assert_eq!(
        refused.to_string(),
        "polygon must have >= 3 distinct points, got 2"
    );
    assert_eq!(
        ShapeGeometry::polygon(Vec::new()),
        Err(ShapeError::TooFewPoints { count: 0 })
    );
}

#[test]
fn collinear_polygon_is_refused_for_zero_area() {
    let refused =
        ShapeGeometry::polygon(points(&[(0.0, 0.0), (1.0, 1.0), (3.0, 3.0)])).unwrap_err();
    assert_eq!(refused, ShapeError::ZeroArea { area: 0.0 });
    assert_eq!(
        refused.to_string(),
        "polygon must have area > 0 cells², got 0"
    );
}

#[test]
fn self_intersecting_polygon_is_accepted_and_filled_even_odd() {
    let star = ShapeGeometry::polygon(pentagram()).unwrap();
    assert!(!star.contains(point(0.0, 0.0)));
    assert!(star.contains(point(0.0, -7.0)));
}

#[test]
fn rect_contains_its_corner_and_ellipse_its_center() {
    assert!(room().contains(point(1.0, 1.0)));
    assert!(!room().contains(point(0.9, 1.0)));
    let well = ShapeGeometry::ellipse(point(5.0, 4.0), 1.5, 1.5).unwrap();
    assert!(well.contains(point(5.0, 4.0)));
    assert!(well.contains(point(6.5, 4.0)));
    assert!(!well.contains(point(6.6, 4.0)));
}

#[test]
fn polygon_contains_inside_points_only() {
    assert!(corridor().contains(point(10.5, 2.5)));
    assert!(!corridor().contains(point(9.5, 2.0)));
}

#[test]
fn bounds_of_each_shape() {
    assert_eq!(room().bounds(), rect_box((1.0, 1.0), (9.0, 7.0)));
    let well = ShapeGeometry::ellipse(point(5.0, 4.0), 1.5, 1.0).unwrap();
    assert_eq!(well.bounds(), rect_box((3.5, 3.0), (6.5, 5.0)));
    assert_eq!(corridor().bounds(), rect_box((9.0, 1.5), (11.0, 3.0)));
}

#[test]
fn view_exposes_each_shape() {
    assert_eq!(
        room().view(),
        ShapeView::Rect(rect_box((1.0, 1.0), (9.0, 7.0)))
    );
    let well = ShapeGeometry::ellipse(point(5.0, 4.0), 1.5, 1.0).unwrap();
    let expected = ShapeView::Ellipse {
        center: point(5.0, 4.0),
        rx: 1.5,
        ry: 1.0,
    };
    assert_eq!(well.view(), expected);
    let corridor_points = points(&[(9.0, 3.0), (11.0, 3.0), (11.0, 1.5)]);
    assert_eq!(corridor().view(), ShapeView::Polygon(&corridor_points));
}

#[test]
fn translated_moves_every_point_and_keeps_the_shape() {
    let moved_room = room().translated(2.0, -1.0).unwrap();
    assert_eq!(moved_room.bounds(), rect_box((3.0, 0.0), (11.0, 6.0)));
    let well = ShapeGeometry::ellipse(point(5.0, 4.0), 1.5, 1.0).unwrap();
    let moved_well = ShapeGeometry::ellipse(point(7.0, 3.0), 1.5, 1.0).unwrap();
    assert_eq!(well.translated(2.0, -1.0).unwrap(), moved_well);
    let moved = points(&[(11.0, 2.0), (13.0, 2.0), (13.0, 0.5)]);
    assert_eq!(
        corridor().translated(2.0, -1.0).unwrap(),
        ShapeGeometry::polygon(moved).unwrap()
    );
}

#[test]
fn translated_refuses_a_non_finite_offset() {
    assert!(matches!(
        room().translated(f32::NAN, 0.0),
        Err(ShapeError::World(_))
    ));
}

#[test]
fn fitted_doubles_the_width_of_ellipse_and_polygon() {
    let from = rect_box((0.0, 0.0), (2.0, 2.0));
    let to = rect_box((0.0, 0.0), (4.0, 2.0));
    let well = ShapeGeometry::ellipse(point(1.0, 1.0), 1.0, 1.0).unwrap();
    let wide = ShapeGeometry::ellipse(point(2.0, 1.0), 2.0, 1.0).unwrap();
    assert_eq!(well.fitted(from, to).unwrap(), wide);
    let triangle = ShapeGeometry::polygon(points(&[(0.0, 0.0), (2.0, 0.0), (1.0, 2.0)])).unwrap();
    let doubled = points(&[(0.0, 0.0), (4.0, 0.0), (2.0, 2.0)]);
    assert_eq!(
        triangle.fitted(from, to).unwrap(),
        ShapeGeometry::polygon(doubled).unwrap()
    );
}

#[test]
fn fitted_moves_the_box_origin_too() {
    let fitted = room().fitted(room().bounds(), rect_box((-4.0, 0.0), (0.0, 3.0)));
    assert_eq!(fitted.unwrap().bounds(), rect_box((-4.0, 0.0), (0.0, 3.0)));
}

#[test]
fn fitted_into_a_zero_width_box_is_refused() {
    let flat = rect_box((0.0, 0.0), (0.0, 2.0));
    let from = room().bounds();
    assert!(matches!(
        room().fitted(from, flat),
        Err(ShapeError::Rect { .. })
    ));
    let well = ShapeGeometry::ellipse(point(5.0, 4.0), 1.5, 1.0).unwrap();
    assert!(matches!(
        well.fitted(from, flat),
        Err(ShapeError::Ellipse { .. })
    ));
    let squashed = corridor().fitted(corridor().bounds(), flat);
    assert!(matches!(
        squashed,
        Err(ShapeError::TooFewPoints { count: 2 })
    ));
}

#[test]
fn serde_round_trips_the_three_shapes() {
    let cases = [
        r#"{"kind":"rect","min":[1,1],"max":[9,7]}"#,
        r#"{"kind":"ellipse","center":[5,4],"radii":[1.5,1.5]}"#,
        r#"{"kind":"polygon","points":[[9,3],[11,3],[11,1.5]]}"#,
    ];
    for json in cases {
        let shape: ShapeGeometry = serde_json::from_str(json).unwrap();
        let written = serde_json::to_string(&shape).unwrap();
        assert_eq!(
            serde_json::from_str::<ShapeGeometry>(&written).unwrap(),
            shape
        );
    }
    let read: ShapeGeometry = serde_json::from_str(cases[0]).unwrap();
    assert_eq!(read, room());
}

#[test]
fn serde_writes_the_contract_shape() {
    let json = serde_json::to_string(&room()).unwrap();
    assert_eq!(json, r#"{"kind":"rect","min":[1.0,1.0],"max":[9.0,7.0]}"#);
    let well = ShapeGeometry::ellipse(point(5.0, 4.0), 1.5, 1.0).unwrap();
    let json = serde_json::to_string(&well).unwrap();
    assert_eq!(
        json,
        r#"{"kind":"ellipse","center":[5.0,4.0],"radii":[1.5,1.0]}"#
    );
}

#[test]
fn serde_refuses_invalid_shapes() {
    let refused = [
        r#"{"kind":"rect","min":[1,1],"max":[1,3]}"#,
        r#"{"kind":"ellipse","center":[5,4],"radii":[1.5,0]}"#,
        r#"{"kind":"polygon","points":[[0,0],[1,1],[2,2]]}"#,
        r#"{"kind":"rect","min":[1,1],"max":[9,7],"fill":"red"}"#,
        r#"{"kind":"circle","center":[5,4]}"#,
    ];
    for json in refused {
        assert!(
            serde_json::from_str::<ShapeGeometry>(json).is_err(),
            "{json}"
        );
    }
}
