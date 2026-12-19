use daidalos_core::document::{Rotation, TextureId, TextureOffset, TextureRef, TextureScale};
use daidalos_core::geometry::{WorldPoint, WorldRect};
use uuid::Uuid;

use super::*;

fn id(n: u128) -> ShapeId {
    ShapeId::from_uuid(Uuid::from_u128(n))
}

fn solid(color: Color) -> Paint {
    Paint::Solid(color)
}

fn sand_texture() -> Paint {
    Paint::Texture {
        texture: TextureRef::Builtin {
            id: TextureId::new("areia").expect("valid id"),
        },
        scale: TextureScale::DEFAULT,
        fallback: MAP_PALETTE[6].0,
        rotation: Rotation::default(),
        offset: TextureOffset::default(),
    }
}

fn square(n: u128, fill: Option<Paint>, stroke: Option<ShapeStroke>) -> AreaFill {
    let corner = WorldPoint::new(0.0, 0.0).expect("finite");
    let far = WorldPoint::new(1.0, 1.0).expect("finite");
    let geometry = ShapeGeometry::rect(WorldRect::from_corners(corner, far)).expect("valid");
    AreaFill::new(id(n), geometry, fill, stroke)
}

fn water_stroke() -> ShapeStroke {
    ShapeStroke {
        paint: solid(MAP_PALETTE[5].0),
        width: StrokeWidth::DEFAULT,
    }
}

#[test]
fn style_makes_the_area_fill_with_each_part_only_when_on() {
    let item = square(3, None, None);
    let well = || item.geometry().shape().expect("a shape").clone();
    let standard = ShapeStyle::default().area_fill(id(3), well());
    assert_eq!(standard.fill(), Some(&solid(MAP_PALETTE[0].0)));
    assert_eq!(standard.stroke(), None);
    let outline_only = ShapeStyle {
        fill_on: false,
        outline_on: true,
        ..ShapeStyle::default()
    };
    let shape = outline_only.area_fill(id(3), well());
    assert_eq!(
        (shape.fill(), shape.stroke()),
        (None, Some(&outline_only.outline))
    );
}

#[test]
fn both_parts_can_be_off_at_once() {
    let bare = ShapeStyle::default().edited(StyleEdit::FillOn(false));
    assert_eq!((bare.fill_paint(), bare.stroke()), (None, None));
}

#[test]
fn picking_a_color_or_a_width_turns_its_part_on() {
    let bare = ShapeStyle {
        fill_on: false,
        ..ShapeStyle::default()
    };
    let brick = MAP_PALETTE[7].0;
    assert_eq!(
        bare.clone()
            .edited(StyleEdit::Fill(solid(brick)))
            .fill_paint(),
        Some(solid(brick))
    );
    let colored = bare.clone().edited(StyleEdit::OutlineColor(solid(brick)));
    assert_eq!(
        colored.stroke().map(|stroke| stroke.paint),
        Some(solid(brick))
    );
    let thick = StrokeWidth::new(0.25).expect("0.25 is in range");
    let widened = bare.edited(StyleEdit::OutlineWidth(thick));
    assert_eq!(widened.stroke().map(|stroke| stroke.width), Some(thick));
}

#[test]
fn every_stroke_preset_is_a_valid_width() {
    for (cells, _, _) in STROKE_PRESETS {
        assert!(StrokeWidth::new(cells).is_ok(), "{cells}");
    }
    assert_eq!(STROKE_PRESETS[1].0, StrokeWidth::DEFAULT.get());
}

#[test]
fn selected_shapes_show_the_first_style_and_mark_what_differs() {
    let water = MAP_PALETTE[5].0;
    let shapes = [
        square(1, Some(solid(water)), Some(water_stroke())),
        square(2, Some(solid(MAP_PALETTE[0].0)), Some(water_stroke())),
        square(3, Some(solid(water)), None),
    ];
    let selected = SelectedShapes::of(&shapes, &[id(2), id(1)]).expect("two selected");
    assert_eq!(selected.ids, vec![id(1), id(2)]);
    assert_eq!(selected.style.fill_paint(), Some(solid(water)));
    assert_eq!(selected.style.stroke(), Some(water_stroke()));
    let expected = MixedStyle {
        fill: true,
        outline: false,
    };
    assert_eq!(selected.mixed, expected);
    let one = SelectedShapes::of(&shapes, &[id(3)]).expect("one selected");
    assert!(!one.style.outline_on);
    assert_eq!(SelectedShapes::of(&shapes, &[id(9)]), None);
}

#[test]
fn outline_only_shape_shows_the_fill_off_with_the_default_color() {
    let shapes = [square(1, None, Some(water_stroke()))];
    let selected = SelectedShapes::of(&shapes, &[id(1)]).expect("one selected");
    assert!(!selected.style.fill_on);
    assert_eq!(selected.style.fill, solid(MAP_PALETTE[0].0));
}

#[test]
fn filled_and_unfilled_shapes_mark_the_fill_as_mixed() {
    let shapes = [
        square(1, None, None),
        square(2, Some(solid(MAP_PALETTE[0].0)), None),
    ];
    let selected = SelectedShapes::of(&shapes, &[id(1), id(2)]).expect("two selected");
    assert!(selected.mixed.fill);
}

#[expect(
    clippy::option_option,
    reason = "espelha o SetShapeStyle: None não mexe, Some(None) desliga"
)]
fn style_command(fill: Option<Option<Paint>>, stroke: Option<Option<ShapeStroke>>) -> EditCommand {
    EditCommand::SetShapeStyle {
        layer: LayerId::FIRST,
        ids: vec![id(1), id(2)],
        fill,
        stroke,
    }
}

#[test]
fn fill_edits_keep_the_outlines_and_outline_edits_keep_the_fills() {
    let ids = vec![id(1), id(2)];
    let shown = ShapeStyle::default();
    let brick = MAP_PALETTE[7].0;
    let fill = StyleEdit::Fill(solid(brick)).command(shown.clone(), LayerId::FIRST, ids.clone());
    assert_eq!(fill, style_command(Some(Some(solid(brick))), None));
    let off = StyleEdit::FillOn(false).command(shown.clone(), LayerId::FIRST, ids.clone());
    assert_eq!(off, style_command(Some(None), None));
    let on = StyleEdit::OutlineOn(true).command(shown.clone(), LayerId::FIRST, ids);
    assert_eq!(on, style_command(None, Some(Some(shown.outline))));
}

#[test]
fn a_texture_fill_counts_as_different_from_any_solid_color() {
    let shapes = [
        square(1, Some(solid(MAP_PALETTE[6].0)), None),
        square(2, Some(sand_texture()), None),
    ];
    let selected = SelectedShapes::of(&shapes, &[id(1), id(2)]).expect("two selected");
    assert!(selected.mixed.fill);
}

#[test]
fn a_textured_shape_keeps_its_paint_in_the_shown_style() {
    let shapes = [square(1, Some(sand_texture()), None)];
    let selected = SelectedShapes::of(&shapes, &[id(1)]).expect("one selected");
    assert_eq!(selected.style.fill, sand_texture());
    assert!(selected.style.fill_on);
}

#[test]
fn a_stroke_in_the_selected_ids_is_left_out_of_the_style_bar() {
    use daidalos_core::document::{BrushPath, BrushWidth, FloorGeometry, Softness};
    use daidalos_core::geometry::WorldPoint;

    let at = WorldPoint::new(1.0, 1.0).expect("finite");
    let dab = BrushPath::new(vec![at], BrushWidth::DEFAULT, Softness::DEFAULT).expect("one point");
    let stroke = AreaFill::new(
        id(2),
        FloorGeometry::Brush(dab),
        Some(solid(MAP_PALETTE[4].0)),
        None,
    );
    let items = [stroke, square(1, None, None)];
    let selected = SelectedShapes::of(&items, &[id(1), id(2)]).expect("one shape");
    assert_eq!(selected.ids, vec![id(1)]);
    assert!(!selected.mixed.fill, "{:?}", selected.mixed);
    assert_eq!(SelectedShapes::of(&items, &[id(2)]), None);
}
