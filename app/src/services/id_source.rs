//! A porta que sorteia os ids do documento (camadas e formas): o core só os
//! carrega, e o app é quem os gera.

use daidalos_core::document::{AreaId, LayerId, LightId, ObjectId, OpeningId, ShapeId, WallId};
use uuid::Uuid;

/// Gera ids novos de camada e de forma; o fake é o `SequentialIdSource` dos testes.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
/// use daidalos_app::services::{IdSource, UuidV7IdSource};
///
/// let ids: Arc<dyn IdSource> = Arc::new(UuidV7IdSource);
/// assert_ne!(ids.shape_id(), ids.shape_id());
/// ```
pub trait IdSource: Send + Sync {
    /// Um id de camada que o documento ainda não usa.
    fn layer_id(&self) -> LayerId;
    /// Um id de forma que o documento ainda não usa.
    fn shape_id(&self) -> ShapeId;
    /// Um id de parede que o documento ainda não usa.
    fn wall_id(&self) -> WallId;
    /// Um id de porta ou janela que a parede ainda não usa.
    fn opening_id(&self) -> OpeningId;
    /// Um id de objeto que o documento ainda não usa.
    fn object_id(&self) -> ObjectId;
    /// Um id de ponto de luz que o documento ainda não usa.
    fn light_id(&self) -> LightId;
    /// Um id de área de luz que o documento ainda não usa.
    fn area_id(&self) -> AreaId;
}

/// [`IdSource`] por UUID v7 (ordenado pelo tempo, como os ids do server): o
/// único lugar do app que chama `Uuid::now_v7`.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{IdSource, UuidV7IdSource};
///
/// assert_eq!(UuidV7IdSource.layer_id().as_uuid().get_version_num(), 7);
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct UuidV7IdSource;

impl IdSource for UuidV7IdSource {
    fn layer_id(&self) -> LayerId {
        LayerId::from_uuid(Uuid::now_v7())
    }

    fn shape_id(&self) -> ShapeId {
        ShapeId::from_uuid(Uuid::now_v7())
    }

    fn wall_id(&self) -> WallId {
        WallId::from_uuid(Uuid::now_v7())
    }

    fn opening_id(&self) -> OpeningId {
        OpeningId::from_uuid(Uuid::now_v7())
    }

    fn object_id(&self) -> ObjectId {
        ObjectId::from_uuid(Uuid::now_v7())
    }

    fn light_id(&self) -> LightId {
        LightId::from_uuid(Uuid::now_v7())
    }

    fn area_id(&self) -> AreaId {
        AreaId::from_uuid(Uuid::now_v7())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_shape_ids_in_a_row_differ_and_are_version_7() {
        let first = UuidV7IdSource.shape_id().as_uuid();
        let second = UuidV7IdSource.shape_id().as_uuid();
        assert_ne!(first, second);
        assert_eq!(first.get_version_num(), 7);
        assert_eq!(second.get_version_num(), 7);
    }

    #[test]
    fn light_and_area_ids_are_fresh_version_7() {
        let ids = UuidV7IdSource;
        assert_ne!(ids.light_id(), ids.light_id());
        assert_eq!(ids.light_id().as_uuid().get_version_num(), 7);
        assert_eq!(ids.area_id().as_uuid().get_version_num(), 7);
    }

    #[test]
    fn layer_ids_are_version_7() {
        assert_eq!(UuidV7IdSource.layer_id().as_uuid().get_version_num(), 7);
    }
}
