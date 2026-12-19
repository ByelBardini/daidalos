use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    Color, ContentHash, DocumentName, Layer, LayerId, LayerName, LightRadius, LightSource,
    ObjectSize, Paint, Wall, WallId, WallThickness,
};
use uuid::Uuid;

use crate::services::{KitObject, ObjectPack};

use super::*;

fn barrel() -> ObjectChoice {
    ObjectChoice {
        size: ObjectSize::new(1.0, 2.0).expect("valid size"),
        ..builtin("barril")
    }
}

fn placed(placing: &ObjectPlacing) -> Option<PlacedObject> {
    let at = WorldPoint::new(1.5, 2.0).expect("finite");
    placing.object_at(ObjectId::from_uuid(Uuid::from_u128(7)), at)
}

fn down() -> WheelDelta {
    WheelDelta::pixels(0.0, 100.0, 0.0)
}

fn up() -> WheelDelta {
    WheelDelta::pixels(0.0, -100.0, 0.0)
}

fn builtin(id: &str) -> ObjectChoice {
    let object = ObjectPack::find(id).expect("in the pack");
    ObjectChoice::of_pack(object).expect("valid id")
}

fn of_kit(light: Option<LightSource>, blocks_light: bool) -> ObjectChoice {
    ObjectChoice::of_kit(&KitObject {
        hash: ContentHash::from_hex(&"b".repeat(64)).expect("valid hash"),
        name: "Trono de gelo".to_owned(),
        group: None,
        size: ObjectSize::new(2.0, 3.0).expect("valid size"),
        light,
        blocks_light,
        tags: Vec::new(),
    })
}

#[test]
fn a_kit_object_with_light_in_the_kit_is_born_lit() {
    let light = LightSource {
        color: Color::from_hex("#ffb45c").expect("valid color"),
        radius: LightRadius::new(6.0).expect("in range"),
        ..LightSource::DEFAULT
    };
    let object = placed(&chosen(of_kit(Some(light), false))).expect("chosen");
    assert_eq!((object.light, object.blocks_light), (Some(light), false));
}

#[test]
fn a_kit_object_that_blocks_in_the_kit_is_born_blocking() {
    let object = placed(&chosen(of_kit(None, true))).expect("chosen");
    assert_eq!((object.light, object.blocks_light), (None, true));
}

fn chosen(choice: ObjectChoice) -> ObjectPlacing {
    let mut placing = ObjectPlacing::default();
    placing.pick(choice);
    placing
}

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).expect("finite")
}

/// Uma parede de (0, 0) a (4, 0).
fn walled() -> MapDocument {
    let mut map = MapDocument::new(DocumentName::new("Cripta").expect("name"));
    let layer = LayerId::from_uuid(Uuid::from_u128(99));
    let name = LayerName::new("Paredes").expect("name");
    let add = EditCommand::AddLayer {
        layer: Layer::walls_layer(layer, name),
        index: 1,
    };
    add.apply(&mut map).expect("adds the layer");
    let wall = Wall::new(
        WallId::from_uuid(Uuid::from_u128(1)),
        vec![point(0.0, 0.0), point(4.0, 0.0)],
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

/// Onde cai o objeto posto sobre a parede com o cursor em `toward`.
fn dropped(id: &str, toward: (f32, f32)) -> WorldPoint {
    let object = chosen(builtin(id)).placed_on(
        ObjectId::from_uuid(Uuid::from_u128(7)),
        (point(1.0, 0.0), point(toward.0, toward.1)),
        &walled(),
    );
    object.expect("chosen").position
}

#[test]
fn a_torch_is_born_lit_and_a_pillar_blocks() {
    let torch = placed(&chosen(builtin("tocha"))).expect("chosen");
    let light = torch.light.expect("lit");
    assert_eq!((light.radius.get(), torch.blocks_light), (6.0, false));
    let pillar = placed(&chosen(builtin("pilar"))).expect("chosen");
    assert_eq!((pillar.light, pillar.blocks_light), (None, true));
}

#[test]
fn a_barrel_and_an_imported_object_are_born_plain() {
    let hash = ContentHash::from_hex(&"a".repeat(64)).expect("valid hash");
    let imported = ObjectChoice::upload(hash, barrel().size);
    for choice in [barrel(), imported] {
        let object = placed(&chosen(choice)).expect("chosen");
        assert_eq!((object.light, object.blocks_light), (None, false));
    }
}

#[test]
fn a_lit_object_on_a_wall_goes_to_the_side_of_the_raw_cursor() {
    assert_eq!(dropped("tocha", (1.1, 0.3)), point(1.0, 0.15));
    assert_eq!(dropped("tocha", (1.1, -0.3)), point(1.0, -0.15));
}

#[test]
fn an_unlit_object_stays_on_the_wall() {
    assert_eq!(dropped("barril", (1.1, 0.3)), point(1.0, 0.0));
    assert_eq!(dropped("pilar", (1.1, 0.3)), point(1.0, 0.0));
}

#[test]
fn the_next_tint_stays_for_every_object_placed_after_it() {
    let mut placing = chosen(barrel());
    let red = TintEdit::Color(Color::rgb(255, 0, 0));
    placing.retint(red);
    placing.pick(builtin("tocha"));
    let object = placed(&placing).expect("chosen");
    assert_eq!(object.tint, red.applied(None));
    placing.retint(TintEdit::Clear);
    assert_eq!(placed(&placing).expect("chosen").tint, None);
}

#[test]
fn nothing_chosen_places_nothing() {
    assert_eq!(placed(&ObjectPlacing::default()), None);
}

#[test]
fn the_chosen_object_carries_turn_scale_and_mirrors() {
    let mut placing = ObjectPlacing::default();
    placing.pick(barrel());
    placing.wheel(down(), Modifiers::SHIFT);
    placing.wheel(up(), Modifiers::ALT);
    assert!(placing.key(&Key::Character("x".to_owned()), Modifiers::empty()));

    let object = placed(&placing).expect("chosen");
    assert_eq!(object.asset, barrel().asset);
    assert_eq!(object.size, barrel().size);
    assert_eq!(object.position, WorldPoint::new(1.5, 2.0).expect("finite"));
    assert_eq!(object.rotation, Rotation::new(15.0).expect("finite"));
    assert_eq!(object.scale, ObjectScale::new(1.1).expect("in range"));
    assert!(object.flip_x && !object.flip_y);
}

#[test]
fn shift_wheel_turns_on_either_axis_and_wraps_around() {
    let mut placing = ObjectPlacing::default();
    assert!(placing.wheel(WheelDelta::pixels(-100.0, 0.0, 0.0), Modifiers::SHIFT));
    assert_eq!(placing.rotation().degrees(), 345.0);
    placing.wheel(WheelDelta::lines(3.0, 0.0, 0.0), Modifiers::SHIFT);
    assert_eq!(placing.rotation().degrees(), 0.0);
    placing.wheel(WheelDelta::pages(0.0, 1.0, 0.0), Modifiers::SHIFT);
    assert_eq!(placing.rotation().degrees(), 15.0);
    assert_eq!(placing.scale(), ObjectScale::DEFAULT);
}

#[test]
fn alt_wheel_scales_ten_percent_and_stops_at_the_limits() {
    let mut placing = ObjectPlacing::default();
    placing.wheel(down(), Modifiers::ALT);
    assert_eq!(placing.scale().get(), 0.9);
    for _ in 0..200 {
        placing.wheel(down(), Modifiers::ALT);
    }
    assert_eq!(placing.scale().get(), 0.1);
    for _ in 0..200 {
        placing.wheel(up(), Modifiers::ALT);
    }
    assert_eq!(placing.scale().get(), 10.0);
    assert_eq!(placing.rotation(), Rotation::default());
}

#[test]
fn a_plain_or_ctrl_wheel_is_left_to_the_zoom() {
    let mut placing = ObjectPlacing::default();
    for modifiers in [Modifiers::empty(), Modifiers::CONTROL] {
        assert!(!placing.wheel(down(), modifiers), "{modifiers:?}");
    }
    assert_eq!(placing, ObjectPlacing::default());
}

#[test]
fn x_and_y_toggle_each_mirror() {
    let mut placing = ObjectPlacing::default();
    let y = Key::Character("Y".to_owned());
    assert!(placing.key(&y, Modifiers::SHIFT));
    assert!(placing.mirrored(Mirror::Vertical));
    assert!(!placing.mirrored(Mirror::Horizontal));
    placing.key(&y, Modifiers::empty());
    assert!(!placing.mirrored(Mirror::Vertical));
}

#[test]
fn shortcuts_with_ctrl_and_other_keys_do_not_mirror() {
    let mut placing = ObjectPlacing::default();
    let x = Key::Character("x".to_owned());
    assert!(!placing.key(&x, Modifiers::CONTROL));
    assert!(!placing.key(&Key::Character("o".to_owned()), Modifiers::empty()));
    assert!(!placing.key(&Key::Enter, Modifiers::empty()));
    assert_eq!(placing, ObjectPlacing::default());
}
