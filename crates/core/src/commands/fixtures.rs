use uuid::Uuid;

use crate::document::{
    AreaFill, Color, DocumentName, Layer, LayerId, LayerName, MapDocument, Paint, ShapeId,
};
use crate::geometry::{ShapeGeometry, WorldPoint};

pub(super) fn layer_id(n: u128) -> LayerId {
    LayerId::from_uuid(Uuid::from_u128(n))
}

pub(super) fn layer(n: u128) -> Layer {
    Layer::floor(layer_id(n), LayerName::new(&format!("Camada {n}")).unwrap())
}

/// A camada "Chão" de sempre embaixo e as camadas 2..=`count` por cima.
pub(super) fn document_with_layers(count: u128) -> MapDocument {
    let mut document = MapDocument::new(DocumentName::new("Cripta").unwrap());
    document.layers_mut().truncate(1);
    document.layers_mut().extend((2..=count).map(layer));
    document
}

pub(super) fn lighting(n: u128) -> Layer {
    Layer::lighting_layer(layer_id(n), LayerName::new("Luzes").unwrap())
}

pub(super) fn with_shapes(mut target: Layer, ids: &[u128]) -> Layer {
    for &id in ids {
        let center = WorldPoint::new(0.0, 0.0).unwrap();
        let circle = ShapeGeometry::ellipse(center, 1.0, 1.0).unwrap();
        let shape_id = ShapeId::from_uuid(Uuid::from_u128(id));
        let shape = AreaFill::new(
            shape_id,
            circle,
            Some(Paint::Solid(Color::rgb(0, 0, 0))),
            None,
        );
        target.shapes_mut().push(shape);
    }
    target
}
