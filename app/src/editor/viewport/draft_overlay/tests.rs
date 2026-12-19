use daidalos_core::document::{Color, ObjectSize, Rotation, Tint, TintStrength};
use daidalos_core::document::{ObjectAssetId, ObjectId, ObjectRef, ObjectScale};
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
        html.contains("<ellipse class=\"draft-shape\" cx=\"420\" cy=\"350\" rx=\"105\" ry=\"70\""),
        "{html}"
    );
}

#[test]
fn object_preview_is_the_image_at_half_opacity_on_the_cursor() {
    let table = PlacedObject {
        id: ObjectId::from_uuid(uuid::Uuid::nil()),
        asset: ObjectRef::Builtin {
            id: ObjectAssetId::new("barril").expect("valid"),
        },
        position: point(2.0, 3.0),
        size: ObjectSize::new(1.0, 1.0).expect("valid"),
        rotation: Rotation::default(),
        scale: ObjectScale::DEFAULT,
        flip_x: false,
        flip_y: false,
        light: None,
        blocks_light: false,
        tint: None,
        group: None,
    };
    let html = render(DraftView {
        shape: Some(DraftShape::Object(table)),
        snap_cross: None,
    });
    assert!(html.contains("href=\"data:image/png;base64,"), "{html}");
    assert!(html.contains("opacity=\"0.5\""), "{html}");
    assert!(
        html.contains("translate(210 280) rotate(0) scale(70 70)"),
        "{html}"
    );
    assert!(!html.contains(" id="), "{html}");
}

#[test]
fn empty_draft_draws_only_the_group() {
    assert_eq!(
        render(DraftView::default()),
        "<g class=\"draft-overlay\"></g>"
    );
}

#[test]
fn scatter_preview_has_its_own_defs_one_use_per_object_and_the_brush_circle() {
    let barrel = |x| PlacedObject {
        id: ObjectId::from_uuid(uuid::Uuid::nil()),
        asset: ObjectRef::Builtin {
            id: ObjectAssetId::new("barril").expect("valid"),
        },
        position: point(x, 3.0),
        size: ObjectSize::new(1.0, 1.0).expect("valid"),
        rotation: Rotation::default(),
        scale: ObjectScale::DEFAULT,
        flip_x: false,
        flip_y: false,
        light: None,
        blocks_light: false,
        tint: None,
        group: None,
    };
    let html = render(DraftView {
        shape: Some(DraftShape::Scatter {
            center: Some(point(2.0, 3.0)),
            radius: 1.5,
            objects: vec![barrel(2.0), barrel(4.0)],
        }),
        snap_cross: None,
    });
    assert_eq!(
        html.matches("id=\"draft-obj-b-barril\"").count(),
        1,
        "{html}"
    );
    assert_eq!(
        html.matches("href=\"#draft-obj-b-barril\"").count(),
        2,
        "{html}"
    );
    assert!(
        html.contains("class=\"draft-brush\" cx=\"210\" cy=\"280\" r=\"105\""),
        "{html}"
    );
}

#[test]
fn brush_cursor_is_a_circle_of_the_brush_width() {
    let html = render(DraftView {
        shape: Some(DraftShape::BrushCursor {
            center: point(2.0, 3.0),
            width: daidalos_core::document::BrushWidth::DEFAULT,
        }),
        snap_cross: None,
    });
    assert!(
        html.contains("<circle class=\"draft-brush\" cx=\"210\" cy=\"280\" r=\"70\""),
        "{html}"
    );
}

#[test]
fn cell_cursor_is_a_square_over_the_cells() {
    let cells = WorldRect::from_corners(point(1.0, 1.0), point(3.0, 3.0));
    let html = render(DraftView {
        shape: Some(DraftShape::CellCursor(cells)),
        snap_cross: None,
    });
    assert!(
        html.contains(
            "<rect class=\"draft-brush\" x=\"140\" y=\"140\" width=\"140\" height=\"140\""
        ),
        "{html}"
    );
}

fn tinted_barrel(x: f32) -> PlacedObject {
    PlacedObject {
        id: ObjectId::from_uuid(uuid::Uuid::nil()),
        asset: ObjectRef::Builtin {
            id: ObjectAssetId::new("barril").expect("valid"),
        },
        position: point(x, 3.0),
        size: ObjectSize::new(1.0, 1.0).expect("valid"),
        rotation: Rotation::default(),
        scale: ObjectScale::DEFAULT,
        flip_x: false,
        flip_y: false,
        light: None,
        blocks_light: false,
        tint: Some(Tint {
            color: Color::rgb(255, 0, 0),
            strength: TintStrength::new(1.0).expect("in range"),
        }),
        group: None,
    }
}

#[test]
fn tinted_object_preview_has_its_own_draft_filter() {
    let html = render(DraftView {
        shape: Some(DraftShape::Object(tinted_barrel(2.0))),
        snap_cross: None,
    });
    assert_eq!(
        html.matches("<filter id=\"draft-tint-").count(),
        1,
        "{html}"
    );
    assert!(html.contains("filter=\"url(#draft-tint-"), "{html}");
}

#[test]
fn tinted_scatter_preview_shares_one_draft_filter() {
    let html = render(DraftView {
        shape: Some(DraftShape::Scatter {
            center: None,
            radius: 1.5,
            objects: vec![tinted_barrel(2.0), tinted_barrel(4.0)],
        }),
        snap_cross: None,
    });
    assert_eq!(
        html.matches("<filter id=\"draft-tint-").count(),
        1,
        "{html}"
    );
    assert_eq!(
        html.matches("filter=\"url(#draft-tint-").count(),
        2,
        "{html}"
    );
}
