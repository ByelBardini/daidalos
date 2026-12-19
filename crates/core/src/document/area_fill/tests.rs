use uuid::Uuid;

use super::*;
use crate::document::{BrushWidth, GroupId, Softness};
use crate::geometry::{ShapeGeometry, WorldPoint, WorldRect};

#[test]
fn zero_width_refuses_citing_it() {
    let refused = StrokeWidth::new(0.0).unwrap_err();
    assert_eq!(refused, StrokeWidthError::OutOfRange { value: 0.0 });
    assert_eq!(
        refused.to_string(),
        "stroke width must be (0.0, 1.0] cells, got 0"
    );
}

#[test]
fn width_above_one_cell_refuses_citing_it() {
    let refused = StrokeWidth::new(1.01).unwrap_err();
    assert!(refused.to_string().ends_with("got 1.01"), "{refused}");
}

#[test]
fn nan_width_is_refused() {
    assert!(StrokeWidth::new(f32::NAN).is_err());
}

#[test]
fn one_cell_is_the_widest_accepted() {
    assert_eq!(StrokeWidth::new(1.0).unwrap().get(), 1.0);
}

#[test]
fn default_width_is_a_tenth_of_a_cell() {
    assert_eq!(StrokeWidth::default(), StrokeWidth::new(0.1).unwrap());
}

const HEAD: &str = r#"{"id":"00000000-0000-0000-0000-000000000001","geometry":{"kind":"rect","min":[1.0,1.0],"max":[9.0,7.0]},"#;
const TEXTURE: &str = r##"{"kind":"texture","texture":{"kind":"builtin","id":"pedra-lisa"},"scale":2.0,"fallback":"#8a8273"}"##;

fn solid(red: u8, green: u8, blue: u8) -> Paint {
    Paint::Solid(Color::rgb(red, green, blue))
}

fn read(tail: &str) -> AreaFill {
    serde_json::from_str(&format!("{HEAD}{tail}")).unwrap()
}

#[test]
fn stroke_width_out_of_range_in_json_is_refused() {
    let json = r##"{"paint":{"kind":"color","color":"#000000"},"width":0}"##;
    let refused = serde_json::from_str::<ShapeStroke>(json).unwrap_err();
    assert!(refused.to_string().contains("got 0"), "{refused}");
}

#[test]
fn area_fill_round_trips_through_json() {
    let tail = r##""fill":{"kind":"color","color":"#8a8273"},"stroke":{"paint":{"kind":"color","color":"#5b564d"},"width":0.1}}"##;
    let shape = read(tail);
    assert_eq!(shape.id(), ShapeId::from_uuid(Uuid::from_u128(1)));
    assert_eq!(shape.fill(), Some(&solid(0x8a, 0x82, 0x73)));
    assert_eq!(
        serde_json::to_string(&shape).unwrap(),
        format!("{HEAD}{tail}")
    );
}

#[test]
fn texture_fill_and_texture_stroke_coexist() {
    let tail = format!(r#""fill":{TEXTURE},"stroke":{{"paint":{TEXTURE},"width":0.1}}}}"#);
    let shape = read(&tail);
    assert!(shape.fill().is_some_and(Paint::is_texture));
    assert!(
        shape
            .stroke()
            .is_some_and(|stroke| stroke.paint.is_texture())
    );
    assert_eq!(
        serde_json::to_string(&shape).unwrap(),
        format!("{HEAD}{tail}")
    );
}

#[test]
fn shape_with_neither_fill_nor_stroke_is_valid() {
    let tail = r#""fill":null,"stroke":null}"#;
    let shape = read(tail);
    assert!(shape.fill().is_none() && shape.stroke().is_none());
    assert_eq!(
        serde_json::to_string(&shape).unwrap(),
        format!("{HEAD}{tail}")
    );
}

#[test]
fn outline_only_shape_writes_fill_as_null() {
    let tail =
        r##""fill":null,"stroke":{"paint":{"kind":"color","color":"#a0503a"},"width":0.1}}"##;
    let shape = read(tail);
    assert_eq!(shape.fill(), None);
    assert_eq!(
        serde_json::to_string(&shape).unwrap(),
        format!("{HEAD}{tail}")
    );
}

#[test]
fn schema_3_shape_reads_as_solid_paints_and_writes_schema_4() {
    let shape = read(r##""fill":"#8a8273","stroke":{"color":"#5b564d","width":0.1}}"##);
    assert_eq!(shape.fill(), Some(&solid(0x8a, 0x82, 0x73)));
    let stroke = shape.stroke().unwrap();
    assert_eq!(stroke.paint, solid(0x5b, 0x56, 0x4d));
    assert_eq!(stroke.width, StrokeWidth::DEFAULT);
    let written = serde_json::to_string(&shape).unwrap();
    assert!(
        written.contains(r##""fill":{"kind":"color","color":"#8a8273"}"##),
        "{written}"
    );
}

#[test]
fn schema_3_shape_without_paint_reads_without_paint() {
    let shape = read(r#""fill":null,"stroke":null}"#);
    assert!(shape.fill().is_none() && shape.stroke().is_none());
}

#[test]
fn area_fill_with_unknown_field_is_refused() {
    let json = r#"{"id":"00000000-0000-0000-0000-000000000001","geometry":{"kind":"ellipse","center":[0,0],"radii":[1,1]},"fill":null,"stroke":null,"texture":"pedra"}"#;
    let refused = serde_json::from_str::<AreaFill>(json).unwrap_err();
    assert!(refused.to_string().contains("texture"), "{refused}");
}

#[test]
fn fill_that_is_not_a_paint_nor_a_color_is_refused() {
    let json = format!(r#"{HEAD}"fill":"pedra","stroke":null}}"#);
    assert!(serde_json::from_str::<AreaFill>(&json).is_err());
}

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).unwrap()
}

fn path(points: &[(f32, f32)], width: f32, softness: f32) -> BrushPath {
    let points = points.iter().map(|&(x, y)| point(x, y)).collect();
    let width = BrushWidth::new(width).unwrap();
    BrushPath::new(points, width, Softness::new(softness).unwrap()).unwrap()
}

fn rect(min: (f32, f32), max: (f32, f32)) -> ShapeGeometry {
    let corners = WorldRect::from_corners(point(min.0, min.1), point(max.0, max.1));
    ShapeGeometry::rect(corners).unwrap()
}

fn item(geometry: impl Into<FloorGeometry>) -> AreaFill {
    AreaFill::new(ShapeId::from_uuid(Uuid::from_u128(1)), geometry, None, None)
}

/// Sala 4×4 na origem com um recorte de largura 1 em `(1, 1)–(2, 1)`.
fn erased_room() -> AreaFill {
    item(rect((0.0, 0.0), (4.0, 4.0))).erased(path(&[(1.0, 1.0), (2.0, 1.0)], 1.0, 0.0))
}

#[test]
fn erasures_are_read_back_and_written_only_when_present() {
    let erased = erased_room();
    let json = serde_json::to_string(&erased).unwrap();
    assert!(
        json.ends_with(
            r#""erasures":[{"points":[[1.0,1.0],[2.0,1.0]],"width":1.0,"softness":0.0}]}"#
        ),
        "{json}"
    );
    assert_eq!(serde_json::from_str::<AreaFill>(&json).unwrap(), erased);
    let whole = serde_json::to_string(&item(rect((0.0, 0.0), (4.0, 4.0)))).unwrap();
    assert!(!whole.contains("erasures"), "{whole}");
}

#[test]
fn new_style_and_new_geometry_keep_the_erasures() {
    let erased = erased_room();
    let restyled = erased.with_style(Some(solid(1, 2, 3)), None);
    assert_eq!(restyled.fill(), Some(&solid(1, 2, 3)));
    assert_eq!(restyled.erasures(), erased.erasures());
    let reshaped = erased.with_geometry(rect((0.0, 0.0), (9.0, 9.0)));
    assert_eq!(
        reshaped.geometry().shape(),
        Some(&rect((0.0, 0.0), (9.0, 9.0)))
    );
    assert_eq!(reshaped.erasures(), erased.erasures());
}

#[test]
fn moving_the_shape_carries_the_erasure_points() {
    let moved = erased_room()
        .moved_to(rect((10.0, -2.0), (14.0, 2.0)))
        .unwrap();
    assert_eq!(
        moved.erasures(),
        [path(&[(11.0, -1.0), (12.0, -1.0)], 1.0, 0.0)]
    );
    assert_eq!(
        moved.geometry().shape(),
        Some(&rect((10.0, -2.0), (14.0, 2.0)))
    );
}

#[test]
fn doubling_the_shape_scales_the_erasure_points_but_not_the_width() {
    let doubled = erased_room()
        .moved_to(rect((0.0, 0.0), (8.0, 8.0)))
        .unwrap();
    assert_eq!(
        doubled.erasures(),
        [path(&[(2.0, 2.0), (4.0, 2.0)], 1.0, 0.0)]
    );
}

#[test]
fn eraser_crossing_a_stroke_without_a_point_inside_it_touches_it() {
    let stroke = item(FloorGeometry::Brush(path(
        &[(0.0, 0.0), (8.0, 0.0)],
        0.5,
        0.0,
    )));
    let crossing = path(&[(4.0, -3.0), (4.0, 3.0)], 0.25, 0.0);
    assert!(stroke.touched_by(&crossing));
}

#[test]
fn eraser_farther_than_half_its_width_does_not_touch() {
    let room = item(rect((0.0, 0.0), (4.0, 4.0)));
    assert!(room.touched_by(&path(&[(5.0, 2.0)], 2.0, 0.0)));
    assert!(!room.touched_by(&path(&[(5.25, 2.0)], 2.0, 0.0)));
}

#[test]
fn outline_counts_half_its_thickness_for_the_eraser() {
    let stroke = ShapeStroke {
        paint: solid(0, 0, 0),
        width: StrokeWidth::new(1.0).unwrap(),
    };
    let outlined = item(rect((0.0, 0.0), (4.0, 4.0))).with_style(None, Some(stroke));
    assert!(outlined.touched_by(&path(&[(5.5, 2.0)], 2.0, 0.0)));
    assert!(!outlined.touched_by(&path(&[(5.75, 2.0)], 2.0, 0.0)));
}

#[test]
fn point_inside_the_erasure_is_not_painted_and_outside_it_is() {
    let erased = erased_room();
    assert!(!erased.paints(point(1.5, 1.25)));
    assert!(erased.paints(point(1.5, 2.0)));
    assert!(!erased.paints(point(9.0, 9.0)));
}

#[test]
fn soft_erasure_removes_only_its_core() {
    let soft = item(rect((0.0, 0.0), (4.0, 4.0))).erased(path(&[(2.0, 2.0)], 2.0, 1.0));
    assert!(!soft.paints(point(2.5, 2.0)));
    assert!(soft.paints(point(2.75, 2.0)));
}

fn group() -> GroupId {
    GroupId::from_uuid(Uuid::from_u128(9))
}

#[test]
fn grouped_shape_round_trips_through_json() {
    let fill = item(rect((0.0, 0.0), (2.0, 2.0))).with_group(Some(group()));
    let json = serde_json::to_string(&fill).unwrap();
    assert!(
        json.contains(r#""group":"00000000-0000-0000-0000-000000000009""#),
        "{json}"
    );
    assert_eq!(serde_json::from_str::<AreaFill>(&json).unwrap(), fill);
}

#[test]
fn ungrouped_shape_writes_no_group_field() {
    let json = serde_json::to_string(&item(rect((0.0, 0.0), (2.0, 2.0)))).unwrap();
    assert!(!json.contains("group"), "{json}");
}

#[test]
fn every_edit_of_a_grouped_shape_keeps_the_group() {
    let fill = item(rect((0.0, 0.0), (2.0, 2.0))).with_group(Some(group()));
    let dab = vec![WorldPoint::new(1.0, 1.0).unwrap()];
    let dab = BrushPath::new(dab, BrushWidth::DEFAULT, Softness::DEFAULT).unwrap();
    let edited = [
        ("with_style", fill.with_style(Some(solid(1, 2, 3)), None)),
        (
            "with_geometry",
            fill.with_geometry(rect((0.0, 0.0), (3.0, 3.0))),
        ),
        (
            "moved_to",
            fill.moved_to(rect((0.0, 0.0), (4.0, 4.0))).unwrap(),
        ),
        ("erased", fill.erased(dab)),
    ];
    for (name, edited) in edited {
        assert_eq!(edited.group(), Some(group()), "{name}");
    }
}

#[test]
fn shape_leaves_its_group_with_none() {
    let fill = item(rect((0.0, 0.0), (2.0, 2.0)))
        .with_group(Some(group()))
        .with_group(None);
    assert_eq!(fill, item(rect((0.0, 0.0), (2.0, 2.0))));
}
