use daidalos_core::commands::{EditCommand, History};
use daidalos_core::document::{
    AreaFill, Color, DocumentName, LayerId, ObjectAssetId, ObjectId, ObjectScale, ObjectSize,
    Opening, OpeningId, OpeningSprite, OpeningWidth, PlacedObject, Rotation, SegmentFraction,
    ShapeId, ShapeStroke, StrokeWidth, TextureId, TextureOffset, TextureScale, Wall, WallId,
    WallThickness,
};
use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
use uuid::Uuid;

use super::*;
use crate::services::{InMemoryObjectStore, InMemoryTextureStore, OpeningPack};

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).expect("inside the world")
}

fn builtin_texture(id: &str) -> TextureRef {
    TextureRef::Builtin {
        id: TextureId::new(id).expect("a valid id"),
    }
}

fn builtin_object(id: &str) -> ObjectRef {
    ObjectRef::Builtin {
        id: ObjectAssetId::new(id).expect("a valid id"),
    }
}

fn paint(texture: TextureRef) -> Paint {
    Paint::Texture {
        texture,
        scale: TextureScale::DEFAULT,
        fallback: Color::rgb(0, 0, 0),
        rotation: Rotation::default(),
        offset: TextureOffset::default(),
    }
}

fn run(map: &mut MapDocument, command: EditCommand) {
    History::default()
        .execute(map, command)
        .expect("the command applies");
}

fn add_shape(map: &mut MapDocument, fill: TextureRef, stroke: Option<TextureRef>) {
    let circle = ShapeGeometry::ellipse(point(0.0, 0.0), 1.0, 1.0).expect("has area");
    let stroke = stroke.map(|texture| ShapeStroke {
        paint: paint(texture),
        width: StrokeWidth::new(0.2).expect("a valid width"),
    });
    let id = ShapeId::from_uuid(Uuid::from_u128(1));
    let shape = AreaFill::new(id, circle, Some(paint(fill)), stroke);
    let layer = LayerId::FIRST;
    run(map, EditCommand::AddShape { layer, shape });
}

fn add_wall(map: &mut MapDocument, texture: TextureRef) {
    let wall = Wall::new(
        WallId::from_uuid(Uuid::from_u128(2)),
        vec![point(0.0, 0.0), point(3.0, 0.0)],
        false,
        WallThickness::new(0.25).expect("a valid thickness"),
        paint(texture),
        Vec::new(),
    )
    .expect("a straight wall");
    let layer = LayerId::SECOND;
    run(map, EditCommand::AddWall { layer, wall });
}

fn add_objects(map: &mut MapDocument, assets: Vec<ObjectRef>) {
    let objects = assets
        .into_iter()
        .zip(10_u128..)
        .map(|(asset, number)| PlacedObject {
            id: ObjectId::from_uuid(Uuid::from_u128(number)),
            asset,
            position: point(1.0, 1.0),
            size: ObjectSize::new(1.0, 1.0).expect("a valid size"),
            rotation: Rotation::new(0.0).expect("finite"),
            scale: ObjectScale::DEFAULT,
            flip_x: false,
            flip_y: false,
            light: None,
            blocks_light: false,
            tint: None,
            group: None,
        })
        .collect();
    let layer = LayerId::THIRD;
    run(map, EditCommand::AddObjects { layer, objects });
}

fn empty_map() -> MapDocument {
    MapDocument::new(DocumentName::new("Cripta").expect("a valid name"))
}

fn load(map: &MapDocument, textures: &InMemoryTextureStore) -> PackRenderAssets {
    PackRenderAssets::load(map, textures, &InMemoryObjectStore::default())
}

#[test]
fn pack_textures_of_fills_strokes_and_walls_are_delivered() {
    let mut map = empty_map();
    add_shape(
        &mut map,
        builtin_texture("pedra-lisa"),
        Some(builtin_texture("cascalho")),
    );
    add_wall(&mut map, builtin_texture("tijolo-velho"));
    let assets = load(&map, &InMemoryTextureStore::default());
    for id in ["pedra-lisa", "cascalho", "tijolo-velho"] {
        let expected = TexturePack::find(id).expect("in the pack").bytes;
        assert_eq!(assets.texture(&builtin_texture(id)), Some(expected), "{id}");
    }
}

#[test]
fn only_what_the_map_uses_is_loaded() {
    let mut map = empty_map();
    add_wall(&mut map, builtin_texture("pedra-lisa"));
    add_objects(&mut map, vec![builtin_object("barril")]);
    let assets = load(&map, &InMemoryTextureStore::default());
    assert_eq!(assets.texture(&builtin_texture("cascalho")), None);
    assert_eq!(assets.object(&builtin_object("bau")), None);
}

#[test]
fn uploaded_texture_and_object_are_delivered_from_the_stores() {
    let textures = InMemoryTextureStore::default();
    let objects = InMemoryObjectStore::default();
    let texture_bytes = TexturePack::all()[1].bytes;
    let object_bytes = ObjectPack::find("bau").expect("in the pack").bytes;
    let texture = TextureRef::Upload {
        hash: textures.import(texture_bytes).expect("valid").hash,
    };
    let object = ObjectRef::Upload {
        hash: objects
            .import(object_bytes, "Baú", 1.0)
            .expect("valid")
            .hash,
    };
    let mut map = empty_map();
    add_wall(&mut map, texture.clone());
    add_objects(&mut map, vec![object.clone()]);
    let assets = PackRenderAssets::load(&map, &textures, &objects);
    assert_eq!(assets.texture(&texture), Some(texture_bytes));
    assert_eq!(assets.object(&object), Some(object_bytes));
}

#[test]
fn pack_object_is_delivered_and_the_absent_ones_are_none() {
    let hash = ContentHash::from_hex(&"ab".repeat(32)).expect("64 hex digits");
    let missing_object = ObjectRef::Upload { hash: hash.clone() };
    let missing_texture = TextureRef::Upload { hash };
    let mut map = empty_map();
    add_wall(&mut map, missing_texture.clone());
    add_objects(
        &mut map,
        vec![builtin_object("barril"), missing_object.clone()],
    );
    let assets = load(&map, &InMemoryTextureStore::default());
    let barrel = ObjectPack::find("barril").expect("in the pack").bytes;
    assert_eq!(assets.object(&builtin_object("barril")), Some(barrel));
    assert_eq!(assets.object(&missing_object), None);
    assert_eq!(assets.texture(&missing_texture), None);
}

fn opening(number: u128, sprite: OpeningSprite, center: f32) -> Opening {
    Opening {
        id: OpeningId::from_uuid(Uuid::from_u128(number)),
        kind: sprite.kind(),
        segment: 0,
        center: SegmentFraction::new(center).expect("inside the segment"),
        width: OpeningWidth::DEFAULT,
        sprite,
        open: false,
        flip_x: false,
        flip_y: false,
    }
}

#[test]
fn sprite_of_each_opening_of_the_map_is_delivered_and_no_other() {
    let wall = Wall::new(
        WallId::from_uuid(Uuid::from_u128(2)),
        vec![point(0.0, 0.0), point(6.0, 0.0)],
        false,
        WallThickness::DEFAULT,
        paint(builtin_texture("pedra-lisa")),
        vec![
            opening(3, OpeningSprite::DoorReinforced, 0.25),
            opening(4, OpeningSprite::WindowBars, 0.75),
        ],
    )
    .expect("two openings that fit");
    let mut map = empty_map();
    let layer = LayerId::SECOND;
    run(&mut map, EditCommand::AddWall { layer, wall });
    let assets = load(&map, &InMemoryTextureStore::default());
    for sprite in [OpeningSprite::DoorReinforced, OpeningSprite::WindowBars] {
        let expected = OpeningPack::bytes(sprite);
        assert_eq!(assets.opening_sprite(sprite), Some(expected), "{sprite:?}");
    }
    assert_eq!(assets.opening_sprite(OpeningSprite::DoorWood), None);
}
