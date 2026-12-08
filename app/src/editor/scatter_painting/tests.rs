use daidalos_core::document::{ObjectAssetId, ObjectRef, ObjectSize};
use uuid::Uuid;

use super::*;

fn choice(name: &str, width: f32) -> ObjectChoice {
    ObjectChoice {
        asset: ObjectRef::Builtin {
            id: ObjectAssetId::new(name).expect("valid id"),
        },
        size: ObjectSize::new(width, 1.0).expect("valid size"),
    }
}

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).expect("finite")
}

fn ids() -> impl FnMut() -> ObjectId {
    let mut next = 0_u128;
    move || {
        next += 1;
        ObjectId::from_uuid(Uuid::from_u128(next))
    }
}

fn painting() -> ScatterPainting {
    let mut painting = ScatterPainting::default();
    painting.toggle(choice("barril", 1.0));
    painting.toggle(choice("mesa", 2.0));
    painting
}

#[test]
fn the_brush_starts_with_the_approved_values() {
    let brush = ScatterBrush::default();
    assert_eq!((brush.radius(), brush.density()), (1.5, 3));
    assert_eq!(brush.scales(), (60, 110));
    assert!(brush.random_rotation());
}

#[test]
fn the_brush_stays_inside_the_ranges_and_the_scales_never_invert() {
    let brush = ScatterBrush::default()
        .with_radius(0.0)
        .with_density(0)
        .with_scale_min(200);
    assert_eq!((brush.radius(), brush.density()), (0.5, 1));
    assert_eq!(brush.scales(), (200, 200));
    let brush = brush.with_scale_max(0).with_density(99);
    assert_eq!((brush.scales(), brush.density()), ((10, 10), 10));
}

#[test]
fn picking_again_unmarks_only_that_one() {
    let mut painting = painting();
    assert_eq!(painting.chosen().len(), 2);
    painting.toggle(choice("barril", 1.0));
    assert_eq!(painting.chosen(), [choice("mesa", 2.0)]);
}

#[test]
fn the_stroke_creates_what_the_preview_showed_with_the_size_of_each_choice() {
    let mut painting = painting();
    painting.begin(point(1.0, 1.0), 7);
    painting.extend(point(4.0, 1.0));
    let preview = painting.objects(ids());
    assert_eq!(preview.len(), 9, "3 stamps of 3 objects");
    for object in &preview {
        assert!(
            painting
                .chosen()
                .iter()
                .any(|choice| { choice.asset == object.asset && choice.size == object.size })
        );
        assert!((0.6..=1.1).contains(&object.scale.get()), "{object:?}");
    }
    assert_eq!(painting.finish(ids()), preview);
    assert!(!painting.is_painting());
    assert_eq!(painting.objects(ids()), Vec::new());
}

#[test]
fn nothing_marked_starts_no_stroke() {
    let mut painting = ScatterPainting::default();
    painting.begin(point(1.0, 1.0), 7);
    assert!(!painting.is_painting());
    assert_eq!(painting.finish(ids()), Vec::new());
}

#[test]
fn cancel_drops_the_stroke_and_says_whether_there_was_one() {
    let mut painting = painting();
    assert!(!painting.cancel());
    painting.begin(point(1.0, 1.0), 7);
    assert!(painting.cancel());
    assert_eq!(painting.finish(ids()), Vec::new());
}

#[test]
fn moving_without_a_stroke_paints_nothing() {
    let mut painting = painting();
    painting.extend(point(4.0, 1.0));
    assert!(!painting.is_painting());
}
