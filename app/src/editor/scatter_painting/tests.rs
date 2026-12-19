use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    Color, ContentHash, DocumentName, Layer, LayerId, LayerName, LightSource, ObjectSize, Paint,
    Wall, WallId, WallThickness,
};
use uuid::Uuid;

use super::*;
use crate::services::{KitObject, ObjectPack};

fn choice(name: &str, width: f32) -> ObjectChoice {
    let object = ObjectPack::find(name).expect("in the pack");
    ObjectChoice {
        size: ObjectSize::new(width, 1.0).expect("valid size"),
        ..ObjectChoice::of_pack(object).expect("valid id")
    }
}

fn scattered_from_kit(light: Option<LightSource>, blocks_light: bool) -> Vec<PlacedObject> {
    let mut painting = ScatterPainting::default();
    painting.toggle(ObjectChoice::of_kit(&KitObject {
        hash: ContentHash::from_hex(&"b".repeat(64)).expect("valid hash"),
        name: "Trono de gelo".to_owned(),
        group: None,
        size: ObjectSize::new(1.0, 1.0).expect("valid size"),
        light,
        blocks_light,
        tags: Vec::new(),
    }));
    painting.begin(point(1.0, 5.0), 7);
    painting.extend(point(8.0, 5.0));
    painting.finish(&map(), ids())
}

#[test]
fn scattered_kit_objects_are_born_with_the_light_of_the_kit() {
    let lit = scattered_from_kit(Some(LightSource::DEFAULT), false);
    assert_ne!(lit.len(), 0);
    let expected = Some(LightSource::DEFAULT);
    assert!(lit.iter().all(|object| object.light == expected), "{lit:?}");
}

#[test]
fn scattered_kit_objects_are_born_blocking_when_the_kit_says_so() {
    let blocking = scattered_from_kit(None, true);
    assert_ne!(blocking.len(), 0);
    assert!(blocking.iter().all(|object| object.blocks_light));
}

#[test]
fn a_scattered_imported_object_is_born_plain() {
    let mut painting = ScatterPainting::default();
    let hash = ContentHash::from_hex(&"a".repeat(64)).expect("valid hash");
    painting.toggle(ObjectChoice::upload(
        hash,
        ObjectSize::new(1.0, 1.0).expect("valid"),
    ));
    painting.begin(point(1.0, 5.0), 7);
    let objects = painting.finish(&map(), ids());
    assert_ne!(objects.len(), 0);
    assert!(
        objects
            .iter()
            .all(|object| object.light.is_none() && !object.blocks_light)
    );
}

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).expect("finite")
}

fn map() -> MapDocument {
    MapDocument::new(DocumentName::new("Cripta").expect("name"))
}

/// Uma parede de (0, 1) a (10, 1).
fn walled() -> MapDocument {
    let mut map = map();
    let layer = LayerId::from_uuid(Uuid::from_u128(99));
    let name = LayerName::new("Paredes").expect("name");
    let add = EditCommand::AddLayer {
        layer: Layer::walls_layer(layer, name),
        index: 1,
    };
    add.apply(&mut map).expect("adds the layer");
    let wall = Wall::new(
        WallId::from_uuid(Uuid::from_u128(1)),
        vec![point(0.0, 1.0), point(10.0, 1.0)],
        false,
        WallThickness::DEFAULT,
        Paint::Solid(Color::rgb(0, 0, 0)),
        Vec::new(),
    )
    .expect("valid wall");
    let add = EditCommand::AddWall { layer, wall };
    add.apply(&mut map).expect("adds the wall");
    map
}

fn scattered(name: &str, at_y: f32, document: &MapDocument) -> Vec<PlacedObject> {
    let mut painting = ScatterPainting::default();
    painting.toggle(choice(name, 1.0));
    painting.set_brush(ScatterBrush::default().with_radius(0.5).with_density(10));
    painting.begin(point(1.0, at_y), 7);
    painting.extend(point(8.0, at_y));
    painting.finish(document, ids())
}

#[test]
fn scattered_objects_are_born_like_placed_ones() {
    let torches = scattered("tocha", 5.0, &map());
    assert!(torches.iter().all(|torch| torch.light.is_some()));
    assert_ne!(torches.len(), 0);
    let pillars = scattered("pilar", 5.0, &map());
    assert!(pillars.iter().all(|pillar| pillar.blocks_light));
    assert!(pillars.iter().all(|pillar| pillar.light.is_none()));
}

#[test]
fn scattered_lights_over_a_wall_go_to_the_side_of_the_stroke() {
    let torches = scattered("tocha", 1.05, &walled());
    let on_the_wall = |object: &PlacedObject| (object.position.y() - 1.0).abs() < 0.149;
    assert!(!torches.iter().any(on_the_wall), "{torches:?}");
    assert!(scattered("barril", 1.05, &walled()).iter().any(on_the_wall));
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
    painting.toggle(choice("mesa-larga", 2.0));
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
    assert_eq!(painting.chosen(), [choice("mesa-larga", 2.0)]);
}

#[test]
fn the_stroke_creates_what_the_preview_showed_with_the_size_of_each_choice() {
    let mut painting = painting();
    painting.begin(point(1.0, 1.0), 7);
    painting.extend(point(4.0, 1.0));
    let preview = painting.objects(&map(), ids());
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
    assert_eq!(painting.finish(&map(), ids()), preview);
    assert!(!painting.is_painting());
    assert_eq!(painting.objects(&map(), ids()), Vec::new());
}

#[test]
fn nothing_marked_starts_no_stroke() {
    let mut painting = ScatterPainting::default();
    painting.begin(point(1.0, 1.0), 7);
    assert!(!painting.is_painting());
    assert_eq!(painting.finish(&map(), ids()), Vec::new());
}

#[test]
fn cancel_drops_the_stroke_and_says_whether_there_was_one() {
    let mut painting = painting();
    assert!(!painting.cancel());
    painting.begin(point(1.0, 1.0), 7);
    assert!(painting.cancel());
    assert_eq!(painting.finish(&map(), ids()), Vec::new());
}

#[test]
fn moving_without_a_stroke_paints_nothing() {
    let mut painting = painting();
    painting.extend(point(4.0, 1.0));
    assert!(!painting.is_painting());
}

#[test]
fn a_radius_step_is_half_a_cell_and_stays_in_the_range() {
    let brush = ScatterBrush::default();
    let wider = brush.stepped_radius(SizeStep::Up);
    assert!((wider.radius() - 2.0).abs() < f32::EPSILON);
    let smallest = brush.with_radius(ScatterBrush::MIN_RADIUS);
    assert_eq!(smallest.stepped_radius(SizeStep::Down), smallest);
}
