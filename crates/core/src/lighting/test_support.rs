use uuid::Uuid;

use crate::document::{
    DocumentName, Layer, LayerId, LayerName, MapDocument, ObjectAssetId, ObjectId, ObjectRef,
    ObjectScale, ObjectSize, Opening, OpeningId, OpeningKind, OpeningSprite, OpeningWidth, Paint,
    PlacedObject, Rotation, SegmentFraction, Wall, WallId, WallThickness,
};
use crate::geometry::WorldPoint;

pub(super) fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).unwrap()
}

pub(super) fn wall(id: u128, points: &[(f32, f32)], openings: Vec<Opening>) -> Wall {
    Wall::new(
        WallId::from_uuid(Uuid::from_u128(id)),
        points.iter().map(|&(x, y)| point(x, y)).collect(),
        false,
        WallThickness::DEFAULT,
        Paint::Solid(crate::document::Color::rgb(0, 0, 0)),
        openings,
    )
    .unwrap()
}

/// Abertura de 1 célula no meio do primeiro segmento.
pub(super) fn opening(kind: OpeningKind) -> Opening {
    Opening {
        id: OpeningId::from_uuid(Uuid::from_u128(90)),
        kind,
        segment: 0,
        center: SegmentFraction::MIDDLE,
        width: OpeningWidth::DEFAULT,
        sprite: OpeningSprite::default_for(kind),
        open: false,
        flip_x: false,
        flip_y: false,
    }
}

/// Objeto que bloqueia a luz.
pub(super) fn crate_box(center: (f32, f32), size: (f32, f32), degrees: f32) -> PlacedObject {
    PlacedObject {
        id: ObjectId::from_uuid(Uuid::from_u128(50)),
        asset: ObjectRef::Builtin {
            id: ObjectAssetId::new("pilar").unwrap(),
        },
        position: point(center.0, center.1),
        size: ObjectSize::new(size.0, size.1).unwrap(),
        rotation: Rotation::new(degrees).unwrap(),
        scale: ObjectScale::DEFAULT,
        flip_x: false,
        flip_y: false,
        light: None,
        blocks_light: true,
        tint: None,
        group: None,
    }
}

pub(super) fn map_with(walls: Vec<Wall>, objects: Vec<PlacedObject>) -> MapDocument {
    let mut walls_layer = Layer::walls_layer(layer_id(1), LayerName::new("Paredes").unwrap());
    *walls_layer.walls_mut().unwrap() = walls;
    let mut objects_layer = Layer::objects_layer(layer_id(2), LayerName::new("Objetos").unwrap());
    *objects_layer.objects_mut().unwrap() = objects;
    let mut map = MapDocument::new(DocumentName::new("Cripta").unwrap());
    *map.layers_mut() = vec![walls_layer, objects_layer];
    map
}

pub(super) fn hide_all(map: &mut MapDocument) {
    map.layers_mut()
        .iter_mut()
        .for_each(|layer| layer.set_visible(false));
}

fn layer_id(id: u128) -> LayerId {
    LayerId::from_uuid(Uuid::from_u128(id))
}
